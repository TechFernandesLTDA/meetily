// Transcreve um conjunto de áudios com várias configurações do whisper.cpp,
// com os mesmos parâmetros que o app usa em whisper_engine.rs.
//
// Uso: whisper_grade <modelo.bin> <manifesto.tsv> <configs.tsv> <saida.jsonl>
//   manifesto: id \t caminho de PCM f32le mono 16 kHz
//   configs:   nome \t chave=valor,chave=valor (o que faltar segue o app)
#include "whisper.h"

#include <algorithm>
#include <chrono>
#include <cmath>
#include <cstdio>
#include <fstream>
#include <map>
#include <sstream>
#include <string>
#include <vector>

struct Config {
    std::string name;
    std::map<std::string, std::string> kv;
    float num(const char * k, float d) const {
        auto it = kv.find(k);
        return it == kv.end() ? d : std::stof(it->second);
    }
    std::string str(const char * k, const char * d) const {
        auto it = kv.find(k);
        return it == kv.end() ? d : it->second;
    }
};

static std::string esc(const std::string & s) {
    std::string o;
    char buf[8];
    for (unsigned char c : s) {
        if (c == '"' || c == '\\') { o += '\\'; o += (char) c; }
        else if (c < 0x20) { snprintf(buf, sizeof buf, "\\u%04x", c); o += buf; }
        else o += (char) c;
    }
    return o;
}

static std::string trim(const std::string & s) {
    const auto a = s.find_first_not_of(" \t\r\n");
    if (a == std::string::npos) return "";
    return s.substr(a, s.find_last_not_of(" \t\r\n") - a + 1);
}

int main(int argc, char ** argv) {
    if (argc < 5) { fprintf(stderr, "uso: %s modelo manifesto configs saida\n", argv[0]); return 2; }

    std::vector<Config> configs;
    {
        std::ifstream f(argv[3]);
        std::string line;
        while (std::getline(f, line)) {
            if (line.empty()) continue;
            Config c;
            const auto tab = line.find('\t');
            c.name = line.substr(0, tab);
            std::stringstream ss(tab == std::string::npos ? "" : line.substr(tab + 1));
            std::string kv;
            while (std::getline(ss, kv, ',')) {
                const auto eq = kv.find('=');
                if (eq != std::string::npos) c.kv[kv.substr(0, eq)] = kv.substr(eq + 1);
            }
            configs.push_back(c);
        }
    }

    std::vector<std::pair<std::string, std::vector<float>>> audio;
    {
        std::ifstream f(argv[2]);
        std::string line;
        while (std::getline(f, line)) {
            const auto tab = line.find('\t');
            if (tab == std::string::npos) continue;
            std::ifstream a(line.substr(tab + 1), std::ios::binary | std::ios::ate);
            if (!a) { fprintf(stderr, "sem audio: %s\n", line.c_str()); return 3; }
            std::vector<float> pcm(a.tellg() / sizeof(float));
            a.seekg(0);
            a.read((char *) pcm.data(), pcm.size() * sizeof(float));
            audio.emplace_back(line.substr(0, tab), std::move(pcm));
        }
    }

    whisper_context_params cp = whisper_context_default_params();
    cp.use_gpu    = true;
    cp.flash_attn = true; // nível High/Ultra do app
    whisper_context * ctx = whisper_init_from_file_with_params(argv[1], cp);
    if (!ctx) return 4;

    std::ofstream out(argv[4], std::ios::app);
    for (const auto & c : configs) {
        whisper_state * st = whisper_init_state(ctx);
        for (const auto & [id, pcm] : audio) {
            const bool greedy = c.str("strategy", "beam") == "greedy";
            auto p = whisper_full_default_params(greedy ? WHISPER_SAMPLING_GREEDY : WHISPER_SAMPLING_BEAM_SEARCH);
            if (greedy) {
                p.greedy.best_of = (int) c.num("best_of", 1);
            } else {
                p.beam_search.beam_size = (int) c.num("beam", 5);
                p.beam_search.patience  = 1.0f;
                if (c.kv.count("best_of")) p.greedy.best_of = (int) c.num("best_of", 5);
            }
            const std::string lang   = c.str("lang", "pt");
            const std::string prompt = c.str("prompt", "");
            p.language         = lang.c_str();
            p.initial_prompt   = prompt.empty() ? nullptr : prompt.c_str();
            p.no_timestamps    = c.num("no_ts", 1) > 0;
            p.token_timestamps = c.num("tok_ts", 1) > 0;
            p.print_special = p.print_progress = p.print_realtime = p.print_timestamps = false;
            p.suppress_blank             = true;
            p.suppress_non_speech_tokens = c.num("suppress_nst", 1) > 0;
            p.temperature     = c.num("temp", 0.1f); // nível Ultra
            p.temperature_inc = c.num("temp_inc", 0.2f);
            p.max_initial_ts  = 1.0f;
            p.entropy_thold   = c.num("entropy", 2.4f);
            p.logprob_thold   = c.num("logprob", -1.0f);
            p.no_speech_thold = c.num("no_speech", 0.55f);
            p.length_penalty  = c.num("len_pen", -1.0f);
            p.max_len         = (int) c.num("max_len", 200);
            p.split_on_word   = c.num("split_word", 0) > 0;
            p.audio_ctx       = (int) c.num("audio_ctx", 0);
            p.n_threads       = 8;

            const auto t0 = std::chrono::steady_clock::now();
            const int rc = whisper_full_with_state(ctx, st, p, pcm.data(), (int) pcm.size());
            const double ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t0).count();

            std::string app, raw; // app: como o app junta os segmentos; raw: texto corrido
            double lp = 0, pmin = 1;
            int n = 0;
            const int segs = rc == 0 ? whisper_full_n_segments_from_state(st) : 0;
            for (int i = 0; i < segs; ++i) {
                const std::string t = whisper_full_get_segment_text_from_state(st, i);
                raw += t;
                const std::string tt = trim(t);
                if (!tt.empty()) { if (!app.empty()) app += ' '; app += tt; }
                for (int k = 0; k < whisper_full_n_tokens_from_state(st, i); ++k) {
                    const auto d = whisper_full_get_token_data_from_state(st, i, k);
                    if (d.id >= whisper_token_eot(ctx)) continue;
                    lp += std::log(std::max(d.p, 1e-6f));
                    pmin = std::min(pmin, (double) d.p);
                    ++n;
                }
            }
            char nums[200];
            snprintf(nums, sizeof nums, "\"rc\":%d,\"segs\":%d,\"tokens\":%d,\"prob\":%.4f,\"pmin\":%.4f,\"ms\":%.1f",
                     rc, segs, n, n ? std::exp(lp / n) : 0.0, n ? pmin : 0.0, ms);
            out << "{\"config\":\"" << esc(c.name) << "\",\"id\":\"" << esc(id) << "\"," << nums
                << ",\"text\":\"" << esc(app) << "\",\"raw\":\"" << esc(trim(raw)) << "\"}\n";
        }
        out.flush();
        whisper_free_state(st);
        fprintf(stderr, "config pronta: %s\n", c.name.c_str());
    }
    whisper_free(ctx);
    return 0;
}
