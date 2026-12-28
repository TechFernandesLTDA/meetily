/**
 * Texto de erro para a pessoa que usa o app.
 *
 * Os comandos do Rust devolvem erros em inglês, e parte do código compara esse texto
 * ("already in progress", "CANCELLED:"), então ele não muda lá: a tradução acontece só na
 * hora de mostrar. Um erro costuma vir com a causa depois de ": "; a causa também é traduzida.
 * O que não tem tradução aparece como veio, para não esconder informação.
 */

type Rule = readonly [pattern: RegExp, text: string];

const rule = (pattern: string, text: string): Rule => [new RegExp(`^${pattern}$`, 'is'), text];

/** Frases inteiras. `$1`, `$2`… são trechos do original (nome do modelo, do aparelho…). */
const SENTENCES: readonly Rule[] = [
  // Gravação
  rule('recording already in progress', 'Já existe uma gravação em andamento.'),
  rule('recording startup cancelled', 'O início da gravação foi cancelado.'),
  rule('no recording is currently active', 'Não há gravação em andamento.'),
  rule('no recording (manager found|in progress)', 'Não há gravação em andamento.'),
  rule('recording manager not available', 'A gravação já terminou.'),
  rule('recording manager gone during hot-swap', 'A gravação terminou durante a troca de microfone.'),
  rule('active recording has no recording manager', 'A gravação perdeu o controle do áudio. Pare e comece de novo.'),
  rule('recording is already paused', 'A gravação já está pausada.'),
  rule('recording is not paused', 'A gravação não está pausada.'),
  rule('cannot pause when not recording', 'Não há gravação para pausar.'),
  rule('cannot resume when not recording', 'Não há gravação para retomar.'),
  rule('recording stopped', 'A gravação foi parada.'),
  rule('recording stopped during microphone recovery', 'A gravação foi parada durante a recuperação do microfone.'),
  rule('recording stopped — aborting mic hot-swap', 'A gravação foi parada durante a troca de microfone.'),
  rule('session changed (?:before|during) hot-swap.*', 'A gravação mudou durante a troca de microfone.'),
  rule('recording is already active or automatic start is on hold', 'Já há uma gravação, ou o início automático está em espera.'),
  rule('recording failed: unable to initialize speech recognition\\..*', 'Não foi possível preparar o reconhecimento de fala. Confira o modelo de transcrição em Configurações.'),
  rule('recording folder not found', 'A pasta da gravação não foi encontrada.'),
  rule('recording folder path not available for this meeting', 'Esta reunião não tem pasta de gravação.'),
  rule('failed to initialize recording storage', 'Não foi possível preparar a pasta da gravação. Confira o espaço em disco.'),
  rule('no audio checkpoints to merge.*', 'Nenhum áudio foi salvo nesta gravação.'),
  rule('no audio file found in', 'Nenhum arquivo de áudio foi encontrado na pasta.'),
  rule('checkpoints directory does not exist', 'As partes da gravação não foram encontradas.'),
  rule('checkpoint file missing', 'Falta uma parte da gravação.'),
  rule('merged audio file was not created', 'O arquivo final de áudio não foi criado.'),
  rule('ffmpeg not found\\..*', 'O FFmpeg não foi encontrado. Ele é necessário para salvar o áudio.'),
  rule('ffmpeg produced an empty output file\\..*', 'O áudio convertido saiu vazio. O arquivo pode não ter som.'),
  rule('ffmpeg output file not found', 'O áudio convertido não foi encontrado.'),

  // Aparelhos de áudio
  rule("audio device '(.+)' not found; select an available device", 'O aparelho de áudio "$1" não foi encontrado. Escolha outro em Configurações > Gravação.'),
  rule("output device '(.+)' not found", 'A saída de áudio "$1" não foi encontrada.'),
  rule('device not found', 'O aparelho de áudio não foi encontrado.'),
  rule('device not found or no compatible configuration available', 'O aparelho de áudio não foi encontrado ou não é compatível.'),
  rule('no compatible input configuration found for device', 'Este microfone não tem um formato compatível.'),
  rule('no default input device found', 'Nenhum microfone padrão foi encontrado. Conecte um ou escolha outro em Configurações > Gravação.'),
  rule('no default output device found', 'Nenhuma saída de som padrão foi encontrada.'),
  rule('no default microphone is configured in the audio server', 'Nenhum microfone padrão está configurado no sistema.'),
  rule("default input source '(.+)' is not a usable microphone.*", 'A entrada padrão "$1" não é um microfone.'),
  rule('no replacement default audio device is available', 'Nenhum outro aparelho de áudio está disponível.'),
  rule('audio replacement is no longer available', 'O aparelho substituto não está mais disponível.'),
  rule('audio replacement ended during preparation', 'O aparelho substituto foi desconectado.'),
  rule('the default audio device changed during preparation', 'O aparelho de áudio padrão mudou durante o início. Tente de novo.'),
  rule('audio device did not become ready', 'O aparelho de áudio não respondeu. Desconecte, conecte e tente de novo.'),
  rule('device name cannot be empty', 'Escolha um aparelho de áudio.'),
  rule('no audio streams could be created', 'Nenhuma fonte de áudio pôde ser aberta. Confira as permissões de microfone e de áudio do sistema.'),
  rule('your saved microphone selection needs updating\\..*', 'O microfone salvo precisa ser escolhido de novo em Configurações > Gravação.'),
  rule('your saved system-audio selection needs updating\\..*', 'O áudio do sistema salvo precisa ser escolhido de novo em Configurações > Gravação.'),
  rule('your saved .+ selection needs updating\\..*', 'Os aparelhos de áudio salvos precisam ser escolhidos de novo em Configurações > Gravação.'),
  rule('system audio is unavailable\\..*', 'O áudio do sistema não está disponível. Confira se o PulseAudio ou o PipeWire está ativo.'),
  rule('system audio monitoring is already active', 'O monitor do áudio do sistema já está ativo.'),
  rule('system audio monitoring is not active', 'O monitor do áudio do sistema não está ativo.'),
  rule('system audio capture not yet implemented for this platform', 'A captura do áudio do sistema não funciona neste sistema.'),
  rule('core audio is only supported on macos', 'Este recurso só funciona no Mac.'),

  // Modelos
  rule('download already in progress(?: for model: .+)?', 'O download já está em andamento.'),
  rule('model (.+) is already being downloaded', 'O modelo $1 já está sendo baixado.'),
  rule('download timeout.*no data received for 30 seconds', 'O download parou de receber dados. Confira a internet e tente de novo.'),
  rule('downloaded model file is too small.*', 'O modelo baixado veio incompleto. Baixe de novo.'),
  rule('voice model download cancelled', 'O download do modelo de voz foi cancelado.'),
  rule("(?:parakeet )?model '?(.+?)'? is corrupted.*", 'O modelo $1 está danificado. Apague-o e baixe de novo em Configurações > Transcrição.'),
  rule("(?:parakeet )?model '?(.+?)'? is currently downloading.*", 'O modelo $1 ainda está sendo baixado. Aguarde o fim do download.'),
  rule("(?:parakeet )?model '?(.+?)'? is not downloaded.*", 'O modelo $1 não está neste computador. Baixe-o em Configurações > Transcrição.'),
  rule("model '(.+)' is not supported and no other models are available\\..*", 'O modelo $1 não é compatível e não há outro instalado. Baixe um em Configurações > Transcrição.'),
  rule("model file not found: .+\\. please download the model '(.+)' first\\.", 'O modelo $1 não está neste computador. Baixe-o primeiro.'),
  rule("(?:parakeet )?model '?([^:]+?)'? not found", 'O modelo $1 não foi encontrado.'),
  rule("(?:parakeet )?model '?([^']+?)'? has (?:an )?error:.*", 'O modelo $1 está com problema. Baixe-o de novo em Configurações > Transcrição.'),
  rule('no (?:whisper|parakeet) models are available\\..*', 'Nenhum modelo de transcrição está instalado. Baixe um em Configurações > Transcrição.'),
  rule('no (?:parakeet )?model loaded\\..*', 'Nenhum modelo de transcrição está carregado. Escolha um em Configurações > Transcrição.'),
  rule('can only delete corrupted or available.*', 'Este modelo não pode ser apagado agora.'),
  rule('invalid model file.*', 'O arquivo do modelo é inválido. Apague-o e baixe de novo.'),
  rule('model file (.+) has correct size but appears corrupted.*', 'O arquivo do modelo está danificado. Apague-o e baixe de novo.'),
  rule('(?:unsupported|unknown) (?:parakeet )?model', 'Este modelo não é compatível.'),
  rule('unsupported model for download validation', 'Este modelo não é compatível.'),
  rule('(?:parakeet models|models) directory not initialized', 'A pasta de modelos ainda não está pronta. Reinicie o app.'),
  rule('model name is required', 'Escolha um modelo.'),
  rule('(?:whisper|parakeet) engine not initialized\\.?.*', 'O reconhecimento de fala ainda não está pronto. Aguarde alguns segundos e tente de novo.'),
  rule('parakeet engine initialized but no model loaded\\..*', 'Nenhum modelo de transcrição está carregado. Escolha um em Configurações > Transcrição.'),
  rule('failed to initialize transcription engine', 'Não foi possível preparar o reconhecimento de fala.'),
  rule('failed to get initialized engine', 'O reconhecimento de fala ainda não está pronto. Tente de novo.'),
  rule('cannot initialize whisper engine.*', 'O provedor de transcrição mudou durante o início. Tente de novo.'),
  rule("provider '(.+)' is not supported for local transcription\\..*", 'O provedor $1 não transcreve neste computador. Escolha Whisper ou Parakeet.'),
  rule('retranscription requires whisper\\..*', 'Para escolher o idioma ao transcrever de novo, use um modelo Whisper.'),
  rule('model manager not initialized', 'O gerenciador de modelos ainda não está pronto. Aguarde e tente de novo.'),
  rule('sidecar (?:not running|manager not initialized.*)', 'A IA local não está em execução. Tente de novo.'),
  rule('llama-helper binary not found\\..*', 'O componente da IA local não foi encontrado. Reinstale o app.'),

  // Importar e transcrever de novo
  rule('import already in progress', 'Já existe uma importação em andamento.'),
  rule('no import in progress', 'Não há importação em andamento.'),
  rule('import cancelled', 'A importação foi cancelada.'),
  rule('retranscription cancelled', 'A nova transcrição foi cancelada.'),
  rule('frame count not available in metadata', 'O arquivo não informa a duração do áudio.'),
  rule('retranscription already in progress', 'Já existe uma nova transcrição em andamento.'),
  rule('no retranscription in progress', 'Não há nova transcrição em andamento.'),
  rule('no speech detected in audio file', 'Nenhuma fala foi encontrada no áudio.'),
  rule('no audio track found in file', 'O arquivo não tem faixa de áudio.'),
  rule('no audio samples decoded from file', 'Não foi possível ler o áudio do arquivo.'),
  rule('no audio data provided for encoding', 'Não há áudio para salvar.'),
  rule('file too large: (.+?)\\. maximum supported size is (.+)', 'O arquivo tem $1. O máximo é $2.'),
  rule('unsupported format: (.+?)\\. supported: (.+)', 'O formato $1 não é aceito. Use $2.'),
  rule('(?:source )?file (?:not found|does not exist)', 'O arquivo não foi encontrado.'),
  rule('unknown sample rate', 'O arquivo não informa a taxa de amostragem.'),

  // Resumo e IA
  rule('live assist model call failed', 'O modelo da ajuda ao vivo não respondeu.'),
  rule('live assist provider was not recognized', 'O provedor da ajuda ao vivo não foi reconhecido. Escolha outro em Configurações.'),
  rule('no (?:text )?content in llm response', 'O modelo respondeu sem texto. Tente de novo.'),
  rule('final summary contains no visible content.*', 'O resumo voltou vazio. Gere de novo ou troque de modelo.'),
  rule('summary contains no visible content.*', 'O resumo voltou vazio e não foi salvo. Gere de novo ou troque de modelo.'),
  rule('.+ returned no visible summary content after reasoning removal', 'O modelo só devolveu o raciocínio, sem o resumo. Tente outro modelo.'),
  rule('multi-level summarization failed.*', 'Nenhuma parte da reunião pôde ser resumida. Confira o modelo e tente de novo.'),
  rule('summary generation could not complete because transcript section (\\d+) of (\\d+) failed.*', 'A parte $1 de $2 da reunião não pôde ser resumida. Tente de novo.'),
  rule('unsupported llm provider', 'Este provedor de IA não é compatível.'),
  rule('unsupported summary language.*', 'Este idioma não está disponível para o resumo.'),
  rule('invalid api key format', 'A chave de API tem um formato inválido.'),
  rule('invalid authorization header', 'A chave de API tem caracteres inválidos.'),
  rule('invalid provider', 'O provedor é inválido.'),
  rule('custom openai endpoint not configured', 'Informe o endereço do servidor compatível com OpenAI em Configurações.'),
  rule('endpoint url is required', 'Informe o endereço do servidor.'),
  rule('(?:endpoint|url) must start with http:// or https://', 'O endereço precisa começar com http:// ou https://.'),
  rule('connection timed out\\..*', 'O servidor demorou demais para responder. Confira o endereço.'),
  rule('could not connect to endpoint\\..*', 'Não foi possível conectar. Confira o endereço e se o servidor está ligado.'),
  rule("endpoint is reachable but doesn't appear to be openai-compatible\\..*", 'O servidor respondeu, mas não é compatível com OpenAI.'),
  rule('endpoint is reachable but returned invalid json.*', 'O servidor respondeu com um conteúdo inválido.'),
  rule('connection failed with status 401.*', 'O servidor recusou a chave de API.'),
  rule('connection failed with status 403.*', 'A chave de API não tem permissão para este modelo.'),
  rule('connection failed with status 404.*', 'O endereço ou o modelo não existe no servidor.'),
  rule('connection failed with status 429.*', 'O limite de uso do provedor foi atingido. Tente mais tarde.'),
  rule('connection failed with status (\\d+).*', 'O servidor respondeu com erro ($1).'),
  rule('http request failed with status: (.+)', 'O servidor respondeu com erro ($1).'),
  rule('http (\\d+): server returned an error', 'O servidor respondeu com erro ($1).'),
  rule('max tokens must be at least 1', 'O limite de tokens precisa ser de pelo menos 1.'),
  rule('temperature must be between 0\\.0 and 2\\.0', 'A temperatura precisa ficar entre 0 e 2.'),
  rule('top p must be between 0\\.0 and 1\\.0', 'O Top P precisa ficar entre 0 e 1.'),
  rule("template '(.+)' not found\\..*", 'O modelo de resumo "$1" não foi encontrado.'),
  rule('unknown template', 'Este modelo de resumo não existe.'),
  rule('template name cannot be empty', 'Dê um nome ao modelo de resumo.'),
  rule('template description cannot be empty', 'Escreva uma descrição para o modelo de resumo.'),
  rule('template must have at least one section', 'O modelo de resumo precisa de pelo menos uma seção.'),
  rule('section (.+) has empty title', 'A seção $1 está sem título.'),
  rule("section '(.+)' has empty instruction", 'A seção "$1" está sem instrução.'),
  rule("section '(.+)' has invalid format.*", 'A seção "$1" tem um formato inválido.'),

  // Reuniões e banco de dados
  rule('no meeting selected', 'Nenhuma reunião selecionada.'),
  rule("meeting not found(?: or can't convert the json| or could not be deleted)?", 'A reunião não foi encontrada.'),
  rule('no meeting found with id .+', 'A reunião não foi encontrada.'),
  rule('meeting_id cannot be empty', 'Nenhuma reunião selecionada.'),
  rule('failed to update meeting .+', 'Não foi possível atualizar a reunião.'),
  rule('failed to save speaker name for meeting .+', 'Não foi possível salvar o nome da pessoa.'),
  rule('failed to save transcript segment for meeting .+', 'Não foi possível salvar um trecho da transcrição.'),
  rule('transcript save failed', 'Não foi possível salvar a transcrição.'),
  rule('transcript search failed', 'Não foi possível buscar nas transcrições.'),
  rule('meeting reminder cannot be more than 24 hours.*', 'O lembrete pode ser de no máximo 24 horas antes.'),
  rule('invalid external url', 'O endereço do link é inválido.'),
  rule('notification manager not initialized', 'As notificações ainda não estão prontas. Tente de novo.'),
  rule('app state not available', 'O app ainda está iniciando. Tente de novo em alguns segundos.'),

  // Sistema
  rule('.*no space left on device.*', 'O disco está cheio. Libere espaço e tente de novo.'),
  rule('.*(?:permission denied|operation not permitted).*', 'O sistema negou o acesso. Confira as permissões do app.'),
  rule('.*(?:connection refused|tcp connect error).*', 'O servidor não está respondendo. Confira se ele está ligado.'),
  rule('.*(?:dns error|failed to lookup address).*', 'O endereço não foi encontrado. Confira a internet.'),
  rule('.*(?:operation timed out|deadline has elapsed).*', 'O tempo de espera acabou. Tente de novo.'),
  rule('error sending request.*', 'Não foi possível falar com o servidor. Confira a internet.'),
  rule('database is locked', 'O banco de dados está ocupado. Tente de novo.'),
  rule('no such file or directory(?: \\(os error 2\\))?', 'O arquivo não foi encontrado.'),
];

/** Ações de "Failed to <ação>"; a causa, quando existe, vem depois. */
const ACTIONS: Readonly<Record<string, string>> = {
  'start recording': 'iniciar a gravação',
  'start audio recording': 'iniciar a gravação',
  'stop recording': 'parar a gravação',
  'stop audio recording': 'parar a gravação',
  'stop audio streams': 'encerrar a captura de áudio',
  'save recording': 'salvar a gravação',
  'load recording preferences': 'carregar as preferências de gravação',
  'save recording preferences': 'salvar as preferências de gravação',
  'access recording preferences': 'abrir as preferências de gravação',
  'create mic stream': 'abrir o microfone',
  'get microphone config': 'ler a configuração do microfone',
  'get default input config': 'ler a configuração do microfone',
  'trigger microphone permission': 'pedir a permissão do microfone',
  'request permission': 'pedir a permissão',
  'request audio capture permission': 'pedir a permissão de áudio do sistema',
  'request notification permission': 'pedir a permissão de notificações',
  'start system audio capture': 'capturar o áudio do sistema',
  'create core audio capture': 'capturar o áudio do sistema',
  'create core audio stream': 'capturar o áudio do sistema',
  'list audio devices': 'listar os aparelhos de áudio',
  'list system audio devices': 'listar as saídas de áudio',
  'enumerate output devices': 'listar as saídas de áudio',
  'get audio output info': 'ler a saída de áudio',
  'start audio level monitoring': 'iniciar o medidor de volume',
  'stop audio level monitoring': 'parar o medidor de volume',
  'run ffmpeg': 'converter o áudio',
  'finalize audio': 'finalizar o áudio',
  'open audio file': 'abrir o arquivo de áudio',
  'read audio file': 'ler o arquivo de áudio',
  'probe audio format': 'reconhecer o formato do áudio',
  'copy audio file': 'copiar o arquivo de áudio',
  'create decoder': 'ler este formato de áudio',
  'initialize speech recognition': 'preparar o reconhecimento de fala',
  'initialize parakeet speech recognition': 'preparar o reconhecimento de fala',
  'initialize whisper engine': 'preparar o Whisper',
  'initialize parakeet engine': 'preparar o Parakeet',
  'load model': 'carregar o modelo',
  'load parakeet model': 'carregar o modelo',
  'load fallback model': 'carregar o modelo reserva',
  'load whisper model': 'carregar o modelo',
  'download model': 'baixar o modelo',
  'download parakeet model': 'baixar o modelo',
  'start download': 'iniciar o download',
  'pull model': 'baixar o modelo',
  'cancel download': 'cancelar o download',
  'cancel parakeet download': 'cancelar o download',
  'delete model': 'apagar o modelo',
  'delete parakeet model': 'apagar o modelo',
  'discover models': 'procurar os modelos instalados',
  'discover parakeet models': 'procurar os modelos instalados',
  'scan models': 'procurar os modelos instalados',
  'create models directory': 'criar a pasta de modelos',
  'create model directory': 'criar a pasta do modelo',
  'get transcript config': 'ler as configurações de transcrição',
  'query transcript config': 'ler as configurações de transcrição',
  'query config': 'ler as configurações',
  'save transcription model config': 'salvar o modelo de transcrição',
  'set language preference': 'salvar o idioma',
  'delete meeting': 'apagar a reunião',
  'update meeting': 'atualizar a reunião',
  'create meeting': 'criar a reunião',
  'retrieve meeting': 'abrir a reunião',
  'retrieve meeting metadata': 'abrir a reunião',
  'retrieve transcripts': 'abrir a transcrição',
  'retrieve summary': 'abrir o resumo',
  'search transcripts': 'buscar nas transcrições',
  'save transcript': 'salvar a transcrição',
  'save transcripts': 'salvar a transcrição',
  'insert transcript': 'salvar a transcrição',
  'start transaction': 'gravar no banco de dados',
  'commit transaction': 'gravar no banco de dados',
  'delete existing transcripts': 'substituir a transcrição antiga',
  'load template': 'abrir o modelo de resumo',
  'parse template json': 'ler o modelo de resumo',
  'parse llm response': 'entender a resposta do modelo',
  'parse json response': 'entender a resposta do servidor',
  'save custom openai config': 'salvar o servidor de IA',
  'save custom openai configuration': 'salvar o servidor de IA',
  'get custom openai configuration': 'ler o servidor de IA salvo',
  'retrieve custom openai config': 'ler o servidor de IA salvo',
  'save builtin-ai model config': 'salvar o modelo de IA local',
  'create http client': 'preparar a conexão',
  'create download client': 'preparar o download',
  'connect to backend': 'conectar ao servidor',
  'open folder': 'abrir a pasta',
  'open system settings': 'abrir os Ajustes do Sistema',
  'open url': 'abrir o link',
  'import legacy database': 'importar os dados da versão antiga',
  'initialize database manager': 'abrir o banco de dados',
  'initialize fresh database': 'criar o banco de dados',
  'check first launch status': 'verificar o primeiro uso',
  'load onboarding status': 'ler a configuração inicial',
  'save onboarding status': 'salvar a configuração inicial',
  'save completed onboarding status': 'concluir a configuração inicial',
  'reset onboarding status': 'reiniciar a configuração inicial',
  'show notification': 'mostrar a notificação',
  'show test notification': 'mostrar a notificação de teste',
  'clear notifications': 'limpar as notificações',
  'set consent': 'salvar a sua escolha',
  'update settings': 'salvar as configurações',
  'create directory': 'criar a pasta',
  'create file': 'criar o arquivo',
  'write temp file': 'gravar o arquivo temporário',
};

/** Prefixos que só apresentam a causa. */
const PREFIXES: readonly Rule[] = [
  rule('recording cannot start', 'Não foi possível iniciar a gravação.'),
  rule('import failed', 'Não foi possível importar.'),
  rule('retranscription failed', 'Não foi possível transcrever de novo.'),
  rule('(?:whisper |parakeet )?transcription failed(?: (?:on segment|for chunk) \\S+)?', 'Não foi possível transcrever.'),
  rule('file validation failed', 'O arquivo não pôde ser usado.'),
  rule('validation failed|template validation failed', 'Há um campo inválido.'),
  rule('generation failed', 'Não foi possível gerar o texto.'),
  rule('voice model download failed', 'Não foi possível baixar o modelo de voz.'),
  rule('download failed(?: for .+)?', 'O download falhou.'),
  rule('connection failed|backend connection failed', 'Não foi possível conectar.'),
  rule('cannot (?:access|start) microphone', 'Não foi possível usar o microfone.'),
  rule('cannot open audio device', 'Não foi possível abrir o aparelho de áudio.'),
  rule('cannot read (?:audio|file)', 'Não foi possível ler o arquivo.'),
  rule('ffmpeg (?:concat failed|process failed with status)', 'Não foi possível converter o áudio.'),
  rule('audio worker failed|pipeline task failed|audio device query worker failed', 'A captura de áudio parou de repente.'),
  rule('(?:db|database) error', 'O banco de dados respondeu com erro.'),
  rule('database connection failed.*', 'Não foi possível abrir o banco de dados.'),
  rule('error (?:getting meetings|retrieving .+)', 'Não foi possível ler as reuniões.'),
  rule('error deleting meeting .+', 'Não foi possível apagar a reunião.'),
  rule('ollama cli error', 'O Ollama respondeu com erro.'),
  rule('sidecar error', 'A IA local respondeu com erro.'),
  rule('(?:(?:copy|decode|resample) )?(?:task )?join error|(?:decode|resample|vad) task panicked', 'O processamento parou de repente.'),
  rule('vad processing failed', 'Não foi possível separar a fala do silêncio.'),
  rule('file dialog task failed', 'Não foi possível abrir a janela de arquivos.'),
  rule('microphone access required', 'O app precisa de acesso ao microfone.'),
];

const GENERIC = 'Algo deu errado.';

function apply(rules: readonly Rule[], text: string): string | null {
  for (const [pattern, translated] of rules) {
    const match = pattern.exec(text);
    if (match) return translated.replace(/\$(\d)/g, (_, index) => match[Number(index)] ?? '');
  }
  return null;
}

/** `Failed to load model 'x'` e `Failed to load model x` viram a ação "load model". */
function actionOf(head: string): string | null {
  const match = /^failed to (.+)$/i.exec(head);
  if (!match) return null;
  const words = match[1].toLowerCase().replace(/\s*\(http \d+\)$/, '').split(/\s+/);
  for (let size = words.length; size > 0; size -= 1) {
    const action = ACTIONS[words.slice(0, size).join(' ')];
    if (action) return `Não foi possível ${action}.`;
  }
  return null;
}

/** Tradução de uma mensagem conhecida, ou null quando ela não está na lista. */
export function translateError(message: string): string | null {
  const text = message.trim().replace(/^(?:error|uncaught error|❌|⚠️)[:\s]+/i, '');
  const whole = apply(SENTENCES, text);
  if (whole) return whole;

  const separator = text.indexOf(': ');
  const head = separator < 0 ? text : text.slice(0, separator);
  const cause = separator < 0 ? '' : text.slice(separator + 2).trim();
  const translated = apply(SENTENCES, head) ?? apply(PREFIXES, head) ?? actionOf(head);
  if (!translated) return null;
  if (!cause) return translated;
  const reason = translateError(cause);
  if (reason) return reason === translated ? translated : `${translated} ${reason}`;
  return `${translated} (${cause.length > 160 ? `${cause.slice(0, 157)}…` : cause})`;
}

/**
 * Mensagem original, para comparações no código. O Tauri rejeita com texto simples, não com
 * `Error`: `err instanceof Error ? err.message : …` perde a causa.
 */
export function errorMessageOf(error: unknown): string {
  if (error instanceof Error) return error.message.trim();
  if (typeof error === 'string') return error.trim();
  if (error && typeof error === 'object') {
    const { userMessage, message, error: inner } = error as Record<string, unknown>;
    const found = [userMessage, message, inner].find((value): value is string => typeof value === 'string' && value !== '');
    return found?.trim() ?? '';
  }
  return '';
}

/** Texto para mostrar em avisos: traduzido quando conhecido, como veio quando não. */
export function errorText(error: unknown, fallback: string = GENERIC): string {
  const raw = errorMessageOf(error);
  if (!raw) return fallback;
  return translateError(raw) ?? raw;
}
