# Meetily Privacy Policy

*Last updated: [Current Date]*

## Our Privacy-First Commitment

Meetily is built on the principle that your meeting data should remain private and under your control. This privacy policy explains how we handle data in our open-source meeting assistant.

## Data Processing Philosophy

### Local-First Processing
- **Meeting transcription**: Processed entirely on your device using local Whisper models
- **Audio recordings**: Never transmitted to external servers
- **Meeting content**: Remains on your device, unless you choose a cloud AI provider (see [LLM Providers](#llm-providers-optional) and [Meetily Plus](#meetily-plus-optional-cloud-ai))
- **AI summaries**: Generated locally or through your chosen LLM provider

Official builds may fetch seasonal assets from meetily.ai.

### Your Data Ownership
- You own all meeting data, transcripts, and recordings
- Data is stored locally on your device
- No vendor lock-in - export your data anytime
- Complete control over data retention and deletion

## Usage Analytics

### What We Collect
Usage analytics is optional and off by default. When you choose to enable it, Meetily collects minimal, anonymized usage data:

**Application Usage:**
- Feature usage patterns (which tools you use most)
- Session duration and frequency
- Performance metrics (transcription success rates, error frequencies)
- UI interaction patterns (button clicks, navigation flows)

**Technical Metrics:**
- Application version and platform information
- Error logs and crash reports (anonymized)
- Performance benchmarks (processing times, resource usage)

### What We DON'T Collect
We never collect:
- ❌ Meeting content, transcripts, or recordings
- ❌ Personal information or identifiable data
- ❌ File names, meeting titles, or metadata
- ❌ Audio data or voice patterns
- ❌ Participant names or contact information
- ❌ LLM conversations or AI-generated content

### Why We Collect This Data
When enabled, analytics helps us with:
- **Product Quality**: Identifying and fixing bugs that impact user experience
- **Performance Optimization**: Understanding resource usage and system bottlenecks
- **Security**: Detecting potential security issues and vulnerabilities
- **Feature Development**: Making data-driven decisions about new features
- **Open Source Sustainability**: Ensuring the project meets user needs effectively

### Analytics Implementation
- **Provider**: PostHog (privacy-focused analytics platform)
- **Default**: Off by default; analytics starts only after you enable it in settings
- **Anonymization**: All data linked to generated user IDs only - no personal identification
- **Data retention**: 12 months maximum, then automatically deleted
- **Encryption**: All data encrypted in transit using industry-standard protocols
- **Location**: Data processed in accordance with PostHog's privacy policy
- **Access Control**: Strictly limited to core development team members

## Third-Party Services

### LLM Providers (Optional)
If you choose an external LLM provider, the transcript text and your questions are sent to it, and its own privacy policy applies:
- **Anthropic Claude**: Subject to Anthropic's privacy policy
- **Groq**: Subject to Groq's privacy policy
- **OpenAI**, **OpenRouter** or a server you configure: Subject to that service's privacy policy
- **Local Ollama**: Processed entirely on your device

### Meetily Plus (Optional Cloud AI)
**Not available in version 1.9.0:** the app does not offer it and sends nothing to it. This section describes how it would work and will be reviewed before it is turned on.

Meetily Live Plus can use a cloud AI run by Tech Fernandes (R L Fernandes LTDA, Brazil). It is off until you start the free trial or enter a key.

**What is sent, only while Meetily Plus is the selected provider:**
- The transcript text, your notes and your questions, needed to write the answer. Audio is never sent.
- Your Meetily Plus key, and a one-way code of the meeting's internal number, used to count meetings.

**Who processes it:** the text goes through the Tech Fernandes server (techfernandes.com.br) and is processed by DeepSeek, an AI company based in China. According to [its privacy policy](https://cdn.deepseek.com/policies/en-US/deepseek-privacy-policy.html) and [terms of use](https://cdn.deepseek.com/policies/en-US/deepseek-terms-of-use.html), read on December 26, 2026, data is stored in China, no fixed period is given for keeping it, and inputs and outputs may be used, after de-identification, to improve its services and models. We found no way to refuse this that is specific to its API. Do not use Meetily Plus for conversations that must not leave your computer or your country.

**What the Tech Fernandes server keeps:** it does not store the text or the answer, which only pass through memory. It keeps:
- per key: the number of tokens and meetings used, and dates;
- per meeting: the one-way code above and its date;
- for the free trial: a one-way code of the computer's identifier, one of the network address, and the date. The original identifier is never sent;
- in the service log: network address, route and time, replaced as the log fills up.

These records are not erased after a fixed period, and backups are kept for up to 12 months.

**How to stop:** choose another provider and remove the key in Settings. Everything else in the app keeps working on your device.

### Analytics Service (Optional)
- **PostHog**: Used for usage analytics when enabled
- **Data**: Only anonymized usage patterns, no meeting content
- **Control**: Completely optional, off by default, and user-controlled



## Your Privacy Rights

### Data Control
- **Access**: View all data stored locally on your device
- **Export**: Export your data in standard formats
- **Delete**: Remove all data from your device


### Analytics Transparency
- **Open source**: Full analytics implementation available for review in our source code
- **Opt-in**: New and existing installs have analytics disabled until you turn it on
- **Questions**: Contact us for any analytics-related concerns

## Data Security

### Local Security
- Data encrypted at rest using your device's security features
- API keys are kept in the system vault (macOS Keychain, Windows Credential Manager or the Linux Secret Service); if it is not available, in the app's local database
- Meeting data is only transmitted to the cloud provider you choose
- Standard file system permissions protect your data

### Open Source Transparency
- Full source code available for security review
- Community-audited privacy implementations
- No hidden data collection or tracking

## Changes to This Policy

We will notify users of any material changes to this privacy policy through:
- Updates to this document in our GitHub repository
- Release notes for application updates
- In-app notifications for significant privacy changes

## Contact Us

For privacy-related questions or concerns:
- **GitHub Issues**: [Create an issue](https://github.com/Zackriya-Solutions/meeting-minutes/issues)
- **Email**: [Contact form](https://www.zackriya.com/service-interest-form/)
- **Community**: [Discord](https://discord.gg/crRymMQBFH)

## Open Source Commitment

As an open-source project under MIT license, you can:
- Review our complete privacy implementation
- Modify data handling to meet your requirements
- Deploy entirely on your own infrastructure
- Contribute to privacy improvements

---

*This privacy policy applies to Meetily v0.0.5 and later versions. For enterprise deployments, additional privacy controls may be available.*
