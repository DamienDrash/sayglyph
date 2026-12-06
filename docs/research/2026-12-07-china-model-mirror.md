# A model download source reachable from mainland China (2026-12-07)

Sayglyph downloads every model from Hugging Face. Hugging Face is widely reported as unreachable from mainland China ([Rest of World, 2026](https://restofworld.org/2026/china-open-source-ai-hugging-face-modelscope-moark/)), so a person there cannot finish the set-up. This note records which download sources were checked, which files they hold byte for byte, and the decision taken (ADR style).

## Question

Is there a source reachable from mainland China that serves the **same bytes** as the pinned catalogue (`crates/core/src/models.rs`), so that it can be offered without changing which files are accepted?

## Method

- **ModelScope** (modelscope.cn, run by Alibaba's ModelScope community): for each catalogue file, the repository's file tree was read from ModelScope's public API (`/api/v1/models/<repo>/repo/files?Recursive=true`), which publishes each file's size and SHA-256 (the Git LFS object id). A file counts as a copy only if size **and** SHA-256 equal the pinned values. Repositories were found by name and by ModelScope's model search.
- **Download checks:** where the bandwidth allowed (from Germany the Chinese CDN delivered 0.1–3 MB/s), files were downloaded through the exact URL the app uses, pinned to a commit, and hashed with `shasum -a 256`. Each large file was also requested once (one byte) to see where ModelScope redirects: to `cdn-lfs-cn-1.modelscope.cn/prod/lfs-objects/<sha256>`, a content-addressed store keyed by the same SHA-256.
- **Pinning:** `https://modelscope.cn/models/<repo>/resolve/<commit>/<file>` was tried with `master`, with the pinned commit and with a commit that does not exist (all zeros). The pinned commit and `master` returned the same bytes; the unknown commit returned 404, so ModelScope does resolve the revision and does not ignore it.
- **hf-mirror.com** was requested with the app's URL layout.

## Results: ModelScope, per file

| Model id | File | Size | Pinned SHA-256 | ModelScope repository @ commit | Verified by |
|---|---|---|---|---|---|
| `whisper-large-v3-turbo-q5` | `ggml-large-v3-turbo-q5_0.bin` | 574,041,195 | `394221709c…ffa7e2` | `viggocx/whisper.cpp` @ `4793de03c4717891b57b933711203498b13f5110` | published SHA-256; CDN object path |
| `whisper-large-v3-turbo` | `ggml-large-v3-turbo.bin` | 1,624,555,275 | `1fc70f774d…e2bc69` | same | published SHA-256; CDN object path |
| `whisper-small-q5` | `ggml-small-q5_1.bin` | 190,085,487 | `ae85e4a935…120411bb` | same | published SHA-256 |
| `whisper-base-q5` | `ggml-base-q5_1.bin` | 59,707,625 | `422f1ae452…a8898` | same | **downloaded, SHA-256 matches** |
| `whisper-small` | `ggml-small.bin` | 487,601,967 | `1be3a9b206…fea987b` | same | published SHA-256; CDN object path |
| `whisper-base` | `ggml-base.bin` | 147,951,465 | `60ed5bc3dd…5fba2efe` | same | published SHA-256 |
| `silero-vad-v5` | `ggml-silero-v5.1.2.bin` | 885,098 | `29940d98d4…ea2cf` | `ggml-org/whisper-vad` @ `5b021bba178e741a98e4cfed06476d13117adcfb` | **downloaded (pinned commit and `master`), SHA-256 matches** |
| `qwen3-4b` | `Qwen3-4B-Q4_K_M.gguf` | 2,497,280,256 | `7485fe6f11…34fdf5` | `Qwen/Qwen3-4B-GGUF` @ `8cca206c792af04f8d452368bd30b43ec18007f1` | published SHA-256; CDN object path |
| `qwen2.5-1.5b` | `qwen2.5-1.5b-instruct-q4_k_m.gguf` | 1,117,320,736 | `6a1a2eb6d1…e9407e` | `Qwen/Qwen2.5-1.5B-Instruct-GGUF` @ `e8b19c78f775ccbcf6df15ceace6bb5276f09765` | published SHA-256; CDN object path |
| `parakeet-tdt-0.6b-v3-int8` | `encoder.int8.onnx`, `decoder.int8.onnx`, `joiner.int8.onnx`, `tokens.txt` | 670,576,784 | per part | **no identical copy** | see below |

The full hashes are in the catalogue; the table abbreviates them. The test `every_source_has_its_url` in `models.rs` fixes the URLs.

**Whisper.** ModelScope has no repository of the whisper.cpp project or of ggml-org with the ggml Whisper files. Several ModelScope users have uploaded the files of `ggerganov/whisper.cpp`; two hold all six catalogue files byte for byte: `viggocx/whisper.cpp` (one commit, "add models", a complete copy of the Hugging Face repository, 279 downloads when checked) and `iceCream2025/whisper.cpp` (136 downloads). `cjc1887415157/whisper.cpp` (2,382 downloads) has four of the six. The catalogue pins `viggocx/whisper.cpp`, the complete copy. The pinned SHA-256 makes the uploader irrelevant for integrity; it matters for availability (see risks).

**Silero VAD and Qwen.** `ggml-org/whisper-vad`, `Qwen/Qwen3-4B-GGUF` and `Qwen/Qwen2.5-1.5B-Instruct-GGUF` are organisation repositories on ModelScope, uploaded by ModelScope staff accounts (`Cherrytest`, `ai-modelscope`), and are among the most downloaded of their kind (Qwen3-4B-GGUF about 90,000, Qwen2.5-1.5B-Instruct-GGUF about 154,000).

**Parakeet.** Three ModelScope repositories carry the sherpa-onnx int8 export of Parakeet TDT 0.6B v3 (`fenghs/parakeet-tdt-0.6b-v3-sherpa-onnx-nemo-transducer`, `MrLicardo/sherpa-onnx-parakeet-tdt-0.6b-v3-int8`, `rivendell1984/parakeet-v3-sherpa-onnx`). In all three only `tokens.txt` matches; encoder, decoder and joiner are a different export (encoder 652,184,281 bytes instead of 652,282,294; decoder 11,845,275 instead of 11,845,274), probably the archive of the sherpa-onnx GitHub release rather than the Hugging Face repository the catalogue pins. They are not offered: accepting them would change which bytes are accepted. With ModelScope as the source, Parakeet is shown as not available there and the download is refused before any request.

## hf-mirror.com

A community-run reverse proxy that answers Hugging Face's own URL layout (`/<repo>/resolve/<revision>/<file>`), widely used in China. From outside mainland China it does not serve files itself: every request was answered with `308` to `huggingface.co`, so its behaviour inside China could not be tested from here. There is no published operator, terms of service or availability promise, and it may log the IP address and the files requested.

Because Sayglyph checks every file against its pinned SHA-256, any mirror is integrity-safe: it can be slow, missing a file or gone, but it cannot get different bytes installed. hf-mirror.com is therefore **not** built in, but it works as a custom mirror address (`https://hf-mirror.com`) for a person or organisation that decides to trust its operator with the metadata of their downloads.

## Decision

1. **The pinned SHA-256 stays the only trust anchor.** A source decides where the bytes come from and which host sees the request, never which bytes are accepted. Size and SHA-256 are checked during the download exactly as before; a model is moved into place only when every file matches.
2. **A download source with three values:** `huggingface` (default), `modelscope` and `custom` (an organisation's mirror with the layout of Hugging Face, `<base>/<repo>/resolve/<revision>/<file>`, using the Hugging Face repository and revision). Each catalogue entry carries an optional `modelscope` copy (repository and pinned commit); `None` for Parakeet.
3. **Where it is set:** Settings → Models (and the models step of the set-up), `sayglyph models download --source huggingface|modelscope|https://…`, the settings file (`model_source`, `model_mirror_url`) and the policy (`ModelSource`, `ModelMirrorUrl`). Additions only, per `docs/STABILITY.md`; the contract snapshots were updated on purpose.
4. **HTTPS only.** A mirror address must start with `https://`, have a host and contain no credentials, query, fragment, backslash or white space. Plain `http://` is accepted only on 127.0.0.1, localhost and [::1] in test builds (`TEST_HOOKS`), for the local download tests; release builds refuse it. Downloads now set ureq's `https_only`, so a redirect from an `https://` URL to `http://` is refused (before this change it would have been followed; the SHA-256 check made that harmless for integrity, but not for privacy).
5. **Policy:** `ModelSource` fixes the source (users cannot choose another one; a download from another source is refused before any request); `ModelMirrorUrl` alone selects the mirror. A value that cannot be used (unknown name, `custom` without an address, an address that is not `https://`) blocks **all** model downloads, like the other keys that decide what reaches the network. The reason is reported without the value.
6. **No automatic fallback.** If the chosen source cannot be reached, the download fails with a message that names the host and suggests the other source (or, when the policy fixes the source, the administrator). Trying the other source on its own would send requests to a host in another jurisdiction that the person did not choose: a person outside China who chose Hugging Face would suddenly contact Alibaba's servers, and a person in China who chose ModelScope would contact a US host. That is the surprising traffic the privacy promise rules out.
7. **No automatic choice by language or region.** A Chinese user interface does not switch the source: it is also used in Taiwan, Hong Kong, Singapore and elsewhere, and the person should see and choose which host is contacted. The set-up shows the choice next to the download button instead.

## Consequences

- From mainland China, every default model can be downloaded with one setting. Parakeet cannot (only on Hugging Face or an organisation's mirror).
- The audit event `model_downloaded` also records the source.
- PRIVACY.md and DEPLOYMENT.md list the host contacted for each source.

## Risks and open points

- **Whisper copies are kept by a private ModelScope user.** If `viggocx/whisper.cpp` is deleted or its history rewritten, ModelScope downloads of Whisper fail with a clear error; they can never install other bytes. `iceCream2025/whisper.cpp` is a second complete copy and could be added as a fallback entry, or the project could publish its own copy under an organisation account on ModelScope (needs an account and the owner's decision).
- **ModelScope terms.** ModelScope's user agreement applies to whoever downloads; anonymous downloads of public models work without an account today. The licences of the files do not change (identical bytes: Whisper MIT, Silero VAD MIT, Qwen Apache-2.0). Whether offering ModelScope in the app is fine under ModelScope's terms of service was not checked by a lawyer.
- **Only checked from Germany.** Reachability from inside mainland China is taken from public reports, not tested from a Chinese network. ModelScope's CDN host may differ by region.
- **Updates and app downloads** still come from GitHub, which can be slow or blocked in mainland China; the FAQ says so. A mirror for releases is out of scope here.
- **Parakeet on ModelScope** would need a second pinned variant (the sherpa-onnx release export) with its own hashes and a check that it recognises as well; that changes the catalogue and is a separate decision.
