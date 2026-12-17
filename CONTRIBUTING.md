# Ikut membantu

Terima kasih sudah mau membantu. Proyek ini masih kecil, jadi aturannya sederhana.

## Melaporkan masalah

Buka Issue dan tulis:

1. Versi Windows (10 atau 11) dan skala layar (misalnya 125%).
2. Apa yang kamu lakukan, apa yang terjadi, dan apa yang seharusnya terjadi.
3. Isi `dynamic-island.ini` yang kamu ubah, kalau ada.
4. Tangkapan layar kalau masalahnya soal tampilan.

Jangan tempel isi `jadwal.txt`, `catatan.txt`, atau rekaman suara pribadimu.

## Mengirim perubahan

1. Fork repositori ini lalu buat branch baru.
2. Pastikan kode bisa dibangun dan tesnya lolos:
   ```
   cargo build --release
   cargo test
   ```
3. Jalankan `cargo fmt` kalau kamu memakainya, tapi jangan mengubah format file yang tidak kamu sentuh.
4. Buka Pull Request yang menjelaskan sebelum dan sesudah perubahan, dan apa yang sudah kamu coba di Windows.

## Pegangan

- **Tetap ringan.** Tidak ada runtime tambahan (.NET, Python, Node, browser). Tambah pustaka baru hanya kalau benar-benar perlu, dan sebutkan alasannya.
- **Tetap offline.** Fitur tidak boleh mengirim data ke internet tanpa pengguna menyalakannya sendiri.
- **Mikrofon mati secara bawaan.** Fitur yang memakai mikrofon atau kamera harus dinyalakan pengguna, dan harus ada tanda saat sedang dipakai.
- **Bahasa antarmuka Indonesia.** Tulisan untuk pengguna memakai bahasa Indonesia sehari-hari. Komentar kode boleh bahasa Inggris.
- **Kapi karakter orisinal.** Jangan menambah gambar yang meniru karakter, logo, atau merek milik orang lain.
- **Hemat CPU saat diam.** Saat tidak ada yang bergerak, program tidak boleh menggambar apa pun.

Dengan mengirim perubahan, kamu setuju perubahan itu dirilis dengan lisensi MIT proyek ini.
