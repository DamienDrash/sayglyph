# Sayglyph compared with other dictation tools

All facts about other products were read on **2 December 2026** from the sources linked below each table, mostly the vendors' own pricing pages, documentation, privacy policies and repositories. Prices are in US dollars as the pages showed them (MacWhisper only showed euros); regional prices, taxes and promotions differ. *unknown* means the sources did not say. Where sources disagree, both are given. If something here is out of date or wrong, please [open an issue](https://github.com/DamienDrash/sayglyph/issues) with a source.

Sayglyph's own column describes version 1.0. It is stable on macOS, Windows and Linux; the Windows and Linux versions are new and have seen less use on real desktops than macOS. See [PLATFORMS.md](PLATFORMS.md).

## AI dictation apps

| | Sayglyph | Wispr Flow | Superwhisper | Aqua Voice | Willow Voice | VoiceInk | MacWhisper |
|---|---|---|---|---|---|---|---|
| **Price** | free | free tier with a weekly cap; Pro $15/month or $144/year | free with local models; Pro $8.49/month, $84.99/year or $249.99 once | free for 2,000 words; Pro $12/month or $120/year | free Basic; Pro $15/month or $144/year | $25 once (1 Mac), 7-day trial | free; Pro €64 once |
| **Platforms** | macOS, Windows, Linux | macOS, Windows, iOS, Android | macOS, Windows, Linux, iOS, Android | macOS, Windows, iOS, Android | macOS, Windows, iOS, Android | macOS (iOS app sold separately) | macOS (App Store edition also iOS) |
| **Audio processed** | on the device | cloud | local or cloud | cloud | cloud; vendor also claims an offline mode | local or cloud | local or cloud |
| **Open source** | yes, MIT or Apache-2.0 | no | no | no | no | yes, GPL-3.0 | no |
| **Account** | none | yes | unknown (licence key) | yes | yes | unknown (licence key) | unknown (licence key) |
| **Works offline** | yes, after the model download | no | partly: local models yes, most AI formatting no | depends on platform and mode | disputed | yes | yes with local models |
| **AI clean-up** | local model (Qwen3 4B) | cloud | local (S1-mini, English only) or cloud | cloud | cloud | local (Ollama, own) or cloud | local (Ollama, LM Studio) or cloud |
| **Rewrite selected text by voice** | yes | yes (plan-gated) | unknown | yes ("Edit Mode") | unknown | yes | unknown |
| **Styles per app** | yes, 5 categories | yes | yes ("modes") | custom instructions | yes | yes ("Power Mode") | app-specific prompts |
| **Central policy for IT** | managed preferences (MDM), audit log without text | MDM deployment, SSO, SCIM, admin portal, SOC 2, HIPAA BAA | MDM deployment, SSO, SCIM, SOC 2 | SSO, SCIM, SOC 2, HIPAA BAA; MDM unknown | SSO, SOC 2, HIPAA BAA; MDM not mentioned | none found | MDM mentioned in FAQ, details unknown |
| **Telemetry stated** | none | analytics and usage metadata, also with training off | request metadata, product events, crash reports | ad attribution and analytics partners | device and usage data; text only with opt-in | none named | App Store label: usage data, not linked |

### Sources

- **Wispr Flow:** [pricing](https://wisprflow.ai/pricing) · [supported devices](https://docs.wisprflow.ai/articles/1036674442-supported-devices-and-system-requirements) · [what is Flow (internet required)](https://docs.wisprflow.ai/articles/2772472373-what-is-flow) · [Command Mode](https://docs.wisprflow.ai/articles/4816967992-how-to-use-command-mode) · [MDM deployment](https://docs.wisprflow.ai/articles/9363440133-deploy-wispr-flow-via-mdm) · [privacy policy](https://wisprflow.ai/privacy-policy) · [cloud sync and data sharing](https://docs.wisprflow.ai/articles/9609615338-private-cloud-sync-and-data-sharing-preferences-in-wispr-flow) · [features](https://wisprflow.ai/features)
- **Superwhisper:** [plans](https://superwhisper.com/docs/billing/plans.md) (the [pricing page](https://superwhisper.com/pricing) rendered the price unclearly; the plans page was used) · [introduction, platforms, offline](https://superwhisper.com/docs/get-started/introduction.md) · [voice models](https://superwhisper.com/docs/models/voice.md) · [language models](https://superwhisper.com/docs/models/language.md) · [MDM deployment](https://superwhisper.com/docs/enterprise/mdm-deployment.md) · [SSO](https://superwhisper.com/docs/enterprise/saml-sso.md) · [privacy](https://superwhisper.com/privacy)
- **Aqua Voice:** [pricing](https://aquavoice.com/pricing) (yearly total computed from $10/month billed yearly) · [Mac page, cloud processing](https://aquavoice.com/mac) · [FAQ, account and offline](https://aquavoice.com/faq) · [home, Edit Mode](https://aquavoice.com) · [privacy](https://aquavoice.com/privacy)
- **Willow Voice:** [pricing](https://willowvoice.com/pricing) (yearly total computed from $12/month billed yearly) · [security, US cloud](https://willowvoice.com/security) · [home, offline claim](https://willowvoice.com) · [privacy policy](https://willowvoice.com/privacy-policy) · disputed offline mode: [Willow blog](https://willowvoice.com/blog/best-offline-speech-to-text-tools) vs [a competitor's test](https://www.getvoibe.com/resources/is-willow-voice-safe)
- **VoiceInk:** [pricing](https://tryvoiceink.com/pricing) · [home, offline, selected text](https://tryvoiceink.com) · [repository](https://github.com/Beingpax/VoiceInk) · [AI models](https://tryvoiceink.com/docs/ai-models) · [Power Mode](https://tryvoiceink.com/docs/power-mode) · [privacy](https://tryvoiceink.com/privacy)
- **MacWhisper:** [home, pricing, features, FAQ](https://macwhisper.com) · [App Store edition](https://apps.apple.com/us/app/whisper-transcription/id1668083311)

## Built-in, professional and open-source tools

| | Apple Dictation | Windows voice typing (Win+H) | Dragon Professional 16 | Talon | Handy | OpenWhispr | nerd-dictation |
|---|---|---|---|---|---|---|---|
| **Price** | included in macOS | included in Windows | no list price from Nuance; retailers about $699 once | free core; paid Talon+ via Patreon (price not on an official page) | free | free with local models; Pro $80/year | free |
| **Platforms** | macOS (and Apple's other devices) | Windows 11 (Windows 10: older Dictation) | Windows (Mac version ended 2018) | macOS, Windows, Linux (X11: 1.0 is the last public release) | macOS, Windows, Linux | macOS, Windows, Linux; iOS on Pro | Linux |
| **Audio processed** | on the device on Apple silicon in about 25 language groups; otherwise Apple's servers | cloud (Azure); Fluid dictation on the device | unknown from vendor (desktop) | local | local | local or cloud | local (VOSK) |
| **Open source** | no | no | no | no | yes, MIT | yes, MIT | yes, GPL-3.0 |
| **Account** | no | unknown | unknown | not for basic use | no | not for local use | no |
| **Works offline** | partly | no (Fluid dictation and Voice access: yes) | unknown | unknown from vendor | yes | yes with local models | yes |
| **AI clean-up** | Apple Intelligence improves spelling, punctuation and capitals (English, M3 or later, 12 GB+) | Fluid dictation removes fillers and fixes grammar (Copilot+ PCs, English) | not stated | not a stated feature | optional LLM post-processing | yes | no |
| **Commands** | dictation commands; full control in Voice Control | "delete that", "select that"; full control in Voice access | custom commands and macros | programmable command grammar, eye tracking, noises | none found | assistant can edit highlighted text | none |
| **Central policy for IT** | `forceOnDeviceOnlyDictation` restriction | Policy CSP blocks online recognition | Nuance Management Center | individual licence only | none found | SSO, SCIM, audit logs | none |
| **Telemetry stated** | request data kept up to 2 years; audio only with opt-in | unknown | usage reporting in NMC | update logs, crash reports, usage metrics | not mentioned | "no telemetry" | not mentioned |

### Sources

- **Apple Dictation:** [Mac User Guide: dictate](https://support.apple.com/guide/mac-help/mh40584) · [on-device processing on Apple silicon](https://support.apple.com/en-au/guide/mac-help/mh40584/26/mac) · [feature availability, on-device languages](https://www.apple.com/macos/feature-availability/) · [Siri and Dictation privacy](https://www.apple.com/legal/privacy/data/en/ask-siri-dictation/) · [dictation commands](https://support.apple.com/guide/mac-help/commands-for-dictating-text-mh40695/mac) · [Voice Control](https://support.apple.com/guide/mac-help/use-voice-control-mh40719/mac) · MDM key from the [DISA STIG](https://stigviewer.com/stigs/apple_macos_14_sonoma/2024-12-04/finding/V-259530) (Apple's own device management page was not read)
- **Windows:** [voice typing (Azure, internet required)](https://support.microsoft.com/en-us/windows/use-voice-typing-to-talk-instead-of-type-on-your-pc-fec94565-c4bd-329d-e59a-af033fa5689f) · [Fluid dictation](https://support.microsoft.com/en-US/accessibility/windows/voice-access/fluid-dictation) · [Voice access](https://support.microsoft.com/en-us/topic/get-started-with-voice-access-bd2aa2dc-46c2-486c-93ae-3d75f7d053a4) · [Policy CSP Privacy](https://learn.microsoft.com/windows/client-management/mdm/policy-csp-privacy) · Windows Central [reports](https://www.windowscentral.com/microsoft/windows-11/windows-11-is-gaining-a-powerful-set-of-new-ai-productivity-features-in-2026-heres-what-to-expect) wider availability, Microsoft's page still says Copilot+ PCs
- **Dragon:** [Dragon Professional](https://dragon.nuance.com/en-us/dragon-professional) · retail prices: [Staples](https://www.staples.com/product_24581655), [Newegg](https://www.newegg.com/nuance-dragon-professional-16/p/N82E16832182011), [CDW](https://www.cdw.com/product/nuance-dragon-professional-speech-recognition-software-16-us-retail/7411143) · [Mac discontinued (MacRumors, 2018)](https://www.macrumors.com/2018/10/24/nuance-discontinues-dragon-mac/) · Dragon Anywhere's end of sale on 1 July 2026 is reported only by [a competitor](https://www.getvoibe.com/resources/dragon-anywhere-discontinued/) and [users](https://talk.macpowerusers.com/t/dragon-anywhere-ios-no-new-subscriptions-can-be-purchased/46116); [Nuance's page](https://dragon.nuance.com/en-gb/dragon-anywhere-mobile) shows no notice
- **Talon:** [home](https://talonvoice.com/) · [changelog, 1.0 and Linux/X11](https://talonvoice.com/dl/latest/changelog.html) · [EULA, licence and telemetry](https://talonvoice.com/EULA.txt)
- **Handy:** [repository](https://github.com/cjpais/Handy) · [releases](https://github.com/cjpais/Handy/releases)
- **OpenWhispr:** [pricing](https://openwhispr.com/pricing) · [home](https://openwhispr.com/) · [repository](https://github.com/OpenWhispr/openwhispr)
- **nerd-dictation:** [repository](https://github.com/ideasman42/nerd-dictation)

## What others have and Sayglyph does not (yet)

To be fair about the gaps, as of version 0.1:

| Feature | Who has it |
|---|---|
| Windows and Linux apps | Wispr Flow (Windows), Superwhisper, Aqua Voice, Willow, Handy, OpenWhispr. Sayglyph's Windows and Linux versions are [new in 1.0](PLATFORMS.md) |
| iOS and Android apps | Wispr Flow, Superwhisper, Aqua Voice, Willow; VoiceInk and OpenWhispr on iOS |
| Text that appears while you are still speaking | Aqua Voice (Realtime), Superwhisper (Realtime), Talon |
| Context from the screen or the focused field | Wispr Flow, Aqua Voice, Superwhisper, VoiceInk, Willow |
| A dictionary that learns from your corrections | VoiceInk, Willow, OpenWhispr |
| Meeting recording and notes | Wispr Flow, Aqua Voice, Superwhisper, MacWhisper, OpenWhispr |
| Full voice control of the computer | Apple Voice Control, Windows Voice access, Talon |
| SSO, SCIM, team sharing, compliance attestations | Wispr Flow, Superwhisper, Aqua Voice, Willow, OpenWhispr. Sayglyph has no accounts and no server, so it has nothing to sign in to or to certify; policy comes through MDM instead |

Sayglyph does transcribe audio files (`sayglyph transcribe`, and the MCP tool `transcribe_file`), refuses to type into password fields, and offers a command line and an MCP server.
