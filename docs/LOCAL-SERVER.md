# Local server (experimental)

`sayglyph serve` transcribes audio for other programs on the same computer. It speaks the format of OpenAI's transcription API, so programs that let you set a server address can use Sayglyph instead of a cloud service.

It is off unless you run the command, and it stops with the command. The command, its flags and its answers can still change ([Stability](STABILITY.md)).

```bash
sayglyph serve
```

```text
Listening on http://127.0.0.1:17650/v1 (this computer only). Stop with Ctrl+C.
API key: … (new at every start; set SAYGLYPH_API_KEY to keep one)
```

```bash
curl http://127.0.0.1:17650/v1/audio/transcriptions \
  -H "Authorization: Bearer $SAYGLYPH_API_KEY" \
  -F file=@note.m4a -F language=de
```

| Flag | Effect |
|---|---|
| `--port <n>` | another port; `0` takes a free one (default 17650) |
| `--cleanup` | clean up every transcript like a dictation |
| `--json` | print address and key as one line of JSON |

## Addresses

| Address | Answer |
|---|---|
| `GET /v1/models` | the installed speech models |
| `POST /v1/audio/transcriptions` | `{"text": "…"}`, or plain text with `response_format=text` |

Fields of a transcription: `file` (wav everywhere; m4a, mp3, aiff, caf and others through the converter of macOS or an installed ffmpeg), `language` (a code such as `de`; without it the setting applies) and `response_format` (`json` or `text`). `model`, `prompt` and `temperature` are accepted and ignored: the speech model of your settings recognises. Your dictionary is applied with `--cleanup`; without it, it only helps Whisper with spellings. Streaming, timestamps and translation are not supported.

The first request loads the speech model, which stays in memory until the command ends. Settings are read at the start.

## Safety

- It listens on 127.0.0.1 only. There is no option for the network.
- Every request needs the key. Sayglyph never stores it.
- Web pages cannot use it: a request with an `Origin` header or a foreign `Host` is refused.
- It cannot start the microphone, type into apps, or read your history or dictionary.
- The audio is written to a private temporary folder for the converter and deleted before recognition starts. Nothing is added to the history.
- An organisation can block it with `AllowLocalServer = false` ([policy keys](enterprise/DEPLOYMENT.md#policy-keys)). Each start is an entry in the audit log.
