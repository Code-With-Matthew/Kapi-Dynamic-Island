# Pemberitahuan pihak ketiga

Dynamic Island dirilis dengan lisensi MIT (lihat `LICENSE`). Program ini dibangun dengan pustaka Rust berikut. Semuanya ikut dikompilasi ke dalam `dynamic-island.exe` atau hanya dipakai saat kompilasi.

| Pustaka | Lisensi | Dipakai untuk |
|---|---|---|
| windows, windows-core, windows-result, windows-strings, windows-targets, windows_x86_64_gnu / windows_x86_64_msvc (Microsoft) | MIT atau Apache-2.0 | Memanggil fungsi Windows |
| windows-implement, windows-interface (Microsoft) | MIT atau Apache-2.0 | Hanya saat kompilasi |
| proc-macro2, quote, syn | MIT atau Apache-2.0 | Hanya saat kompilasi |
| unicode-ident | (MIT atau Apache-2.0) dan Unicode-3.0 | Hanya saat kompilasi |

Teks lisensi MIT dari pustaka windows-rs:

```
MIT License

Copyright (c) Microsoft Corporation.

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE
```

## Program yang tidak ikut dibagikan

Program berikut bisa dipakai Kapi kalau kamu memasangnya sendiri. Tidak ada satu pun yang ada di repositori atau paket ini.

- **whisper.cpp** (lisensi MIT), untuk perintah suara. Model Whisper dibuat oleh OpenAI dan dirilis dengan lisensi MIT.
- **Piper** (rhasspy/piper, lisensi MIT), untuk suara Kapi. Penerusnya, piper1-gpl, memakai lisensi GPL. Setiap file suara Piper punya lisensinya sendiri; suara bahasa Indonesia `id_ID-news_tts-medium` hanya untuk pemakaian non-komersial (CC BY-NC-SA 4.0).
- **Suara bawaan Windows** dipakai lewat fitur ucapan Windows dan tidak disalin ke paket ini.

## Kapi

Kapi, maskot program ini, adalah karakter orisinal yang dibuat untuk proyek ini. Gambar Kapi ikut dilisensikan MIT bersama kodenya.
