# Dynamic Island untuk Windows


https://github.com/user-attachments/assets/88b01709-5a38-4286-a291-65472c29e98c


Pil hitam kecil di tengah atas layar, ditemani **Kapi**, maskot chibi yang jadi asisten kecil. Ringan, ditulis dengan Rust, satu file exe sekitar 1 MB, dan semuanya jalan di laptop sendiri tanpa internet.

![Gambaran tata letak pulau](maskot/pratinjau-tata-letak.png)

*English summary: a lightweight Dynamic Island for Windows 10 and 11, written in Rust with the Win32 API. It shows media, volume, a taskbar-like control center, reminders and notes, and an original mascot, Kapi, who changes outfits per mode and can take offline voice commands through whisper.cpp. The interface is in Indonesian. MIT licensed.*

## Isinya

- **Pulau yang menyesuaikan diri**: menyatu ke bilah tab browser yang dibesarkan, mengecil jadi garis tipis di atas jendela biasa, dan bersembunyi saat layar penuh. Bisa diseret ke mana saja, juga saat pusat kontrol terbuka, dan bisa dikembalikan ke tengah atas.
- **Musik dan volume**: judul lagu, panel musik dengan gambar album dan progres, roda mouse untuk volume.
- **Pusat kontrol pengganti taskbar**: aplikasi yang terbuka dan disematkan, Start, cari, notifikasi, info sistem, kalender, dan timer fokus.
- **Kapi, asisten offline**: menyapa, mengingatkan jadwal, mencatat, membuka file dan aplikasi, dan berkomentar dengan kalimat yang sudah disiapkan.
- **Baju sesuai mode**: hoodie biasa, ngoding, kerja, game, dan piyama, masing-masing dengan sembilan ekspresi.
- **Suara Kapi**: rekaman sendiri, Piper, atau suara Windows.
- **Perintah suara**: "hai Kapi, buatkan reminder". Memakai whisper.cpp yang dipasang sendiri, mati secara bawaan.
- **Mode**: biasa, fokus, game (pil mini yang tembus klik), dan otomatis.

![Baju Kapi](maskot/kapi-baju.png)

## Memasang

1. Unduh `dynamic-island.exe` dan `dynamic-island.ini` dari halaman Releases, atau bangun sendiri (lihat di bawah).
2. Taruh keduanya di satu folder milikmu, misalnya `C:\Users\NamaKamu\Apps\DynamicIsland`. Jangan di `C:\Program Files`.
3. Klik dua kali `dynamic-island.exe`.

Program belum punya tanda tangan digital, jadi Windows bisa menampilkan "Windows protected your PC". Panduan lengkap, termasuk semua pengaturan dan cara memasang Whisper untuk perintah suara, ada di [docs/PANDUAN.md](docs/PANDUAN.md).

Untuk menghapus, jalankan `hapus-dynamic-island.bat` lalu hapus foldernya.

## Membangun dari kode

Butuh Rust (https://rustup.rs). Di Windows:

```
cargo build --release
```

Hasilnya ada di `target\release\dynamic-island.exe`. Dari Linux:

```
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```

Tes: `cargo test` (di Windows).

## Susunan kode

| File | Isi |
|---|---|
| `src/main.rs` | Jendela, animasi, gambar pulau, dan menu |
| `src/gfx.rs` | Menggambar dengan GDI+ |
| `src/frame.rs` | Jam animasi yang mengikuti irama layar |
| `src/dash.rs`, `src/dock.rs`, `src/sysinfo.rs`, `src/shell.rs` | Pusat kontrol pengganti taskbar |
| `src/media.rs`, `src/audio.rs` | Info lagu dan volume |
| `src/kapi.rs`, `src/brain.rs`, `src/ask.rs` | Kapi sebagai asisten: perintah, jadwal, catatan, komentar |
| `src/mascot.rs` | Gambar dan ekspresi Kapi |
| `src/voice.rs` | Suara Kapi |
| `src/listen.rs` | Perintah suara lewat Whisper |
| `src/config.rs`, `dynamic-island.ini` | Pengaturan |
| `maskot/kapi.py` | Skrip yang menggambar Kapi (SVG untuk setiap baju dan ekspresi) |

## Status

Program ini dibuat dan dikompilasi di Linux, lalu dicoba pemiliknya di satu laptop Windows. Banyak bagian belum diuji di berbagai laptop; daftarnya ada di bagian "Yang belum diuji" di panduan. Laporan masalah dan perbaikan sangat diterima, lihat [CONTRIBUTING.md](CONTRIBUTING.md).

## Lisensi

MIT, lihat [LICENSE](LICENSE). Pustaka dan program pihak ketiga ada di [THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
