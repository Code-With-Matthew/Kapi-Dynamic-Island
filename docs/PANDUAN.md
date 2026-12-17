# Panduan Dynamic Island untuk Windows

Pil hitam kecil di tengah atas layar, ditemani Kapi, karakter chibi berheadphone yang duduk di tepi bawah pil. Biasanya menampilkan jam dan baterai. Saat ada lagu atau video yang diputar, pil melebar dan menampilkan judul serta penyanyinya. Arahkan kursor ke pil lagu, dan pil membesar jadi panel musik: gambar album, judul, progres lagu, dan tombol besar. Saat volume diubah, pil menampilkan batang volume sebentar.

Sejak versi 1.1, Kapi juga bisa **mendengar perintah suara**: bilang "hai Kapi" lalu perintahnya, gratis dan tanpa internet. Gerakan pulau juga lebih halus, dan pulau sekarang tampil di desktop.

Sejak tahap 5, Kapi **ganti baju sesuai mode**: hoodie biasa, hoodie gelap dan kacamata saat ngoding, jas saat kerja, jaket dan headset saat main game, dan piyama di malam hari.

Sejak tahap 4, Kapi juga bisa **bicara dengan suara**, gratis dan tanpa internet: memakai rekaman suaramu sendiri, Piper, atau suara bahasa Indonesia bawaan Windows.

Sejak tahap 3, Kapi juga jadi **asisten kecil**: menyapa, menanyakan kabarmu, mengingatkan jadwal, mencatat, dan membuka file atau folder yang kamu ketik. Semuanya jalan di laptop dengan aturan tetap, tanpa internet dan tanpa layanan berbayar.

Sejak tahap 2, pil juga bisa dibuka jadi **pusat kontrol** yang menggantikan taskbar: aplikasi yang terbuka dan yang disematkan, tombol Start, cari, status, notifikasi, info sistem, kalender, dan timer fokus. Ada juga mode game dan mode fokus.

Program ini satu file `dynamic-island.exe` (sekitar 1 MB), dibuat dengan Rust dan langsung memakai fungsi bawaan Windows. Tidak perlu memasang .NET, Python, atau program lain.

## Yang baru di versi 1.2

- **Pusat kontrol yang terbuka bisa diseret.** Tahan klik kiri di bagian mana saja dari pusat kontrol, lalu geser. Panel ikut kursor dan tetap terbuka. Saat dilepas, panel tetap di tempat itu dan tidak keluar dari layar. Pil kecil nanti muncul di tengah atas panel, atau di tengah bawah panel kalau panel ada di bagian bawah layar, jadi panel membuka lagi di tempat yang sama. Klik biasa tetap jadi klik, karena seretan baru dimulai setelah kursor bergeser sekitar 6 piksel. **Kembalikan ke posisi awal** di menu tetap mengembalikan pulau ke tengah atas.
- **Klik di luar menutup pusat kontrol.** Klik kiri, kanan, atau tengah di mana saja di luar panel langsung menutupnya, dan klik itu tetap sampai ke tempat yang kamu klik. Klik di Kapi, di menu pulau, atau di kotak Tanya Kapi tidak menutupnya.

Versi 1.2.1 membuat perpindahan tampilan lebih halus. Dulu isi pulau sengaja dikosongkan selama bentuknya berubah, lalu muncul tiba-tiba, sehingga terlihat berkedip. Sekarang isi lama memudar keluar dan isi baru memudar masuk sambil bentuknya bergerak. Dua pekerjaan yang bisa membuat gerakan berhenti sesaat juga dipindahkan: menghentikan suara Kapi kini berjalan di latar, dan daftar aplikasi di pusat kontrol dibaca ulang setelah panel selesai membuka.

Versi 1.2.2 memperbaiki dua hal kecil yang terlihat di rekaman. Pertama, kotak Tanya Kapi dulu tertinggal di layar saat pulau diklik atau diseret, karena pulau tidak pernah merebut fokus. Sekarang kotak itu tertutup begitu pulau ditekan (kecuali saat Kapi yang diklik, karena klik di Kapi memang membuka dan menutup kotak), saat pulau mulai diseret, dan saat pusat kontrol dibuka. Kedua, pulau berkedip saat diseret, dilepas, atau diklik. Penyebabnya ada tiga: warna bagian yang tembus pandang (kartu di pusat kontrol dan bayangan) berganti antara gelap dan terang selama bergerak, isi lama dan isi baru sempat sama-sama pudar sehingga pulau terlihat kosong sesaat, dan saat dilepas jendelanya sempat melompat ke tempat baru sebelum meluncur. Ketiganya sudah diperbaiki.

## Yang baru di versi 1.1

### Gerakan lebih halus

Waktu pulau membuka dan menutup, gerakannya tadinya tersendat. Ada lima penyebab yang sudah diperbaiki:

1. Langkah pertama animasi bisa melompat jauh karena jam animasi masih memakai waktu lama. Sekarang langkah pertama selalu satu bingkai layar.
2. Bayangan di bawah panel digambar penuh enam kali setiap bingkai. Sekarang hanya bagian tepinya yang digambar.
3. Selama bergerak, program memakai cara menggabung warna yang lebih cepat, lalu kembali ke cara yang paling rapi saat diam.
4. Isi panel (tulisan, ikon, Kapi) tadinya digambar ulang setiap bingkai selama animasi. Sekarang isinya digambar sekali pada ukuran akhir, lalu hanya digeser.
5. Program hanya mengirim bagian layar yang berubah ke Windows, bukan seluruh jendela.

### Pulau tampil di desktop

Tadinya pulau hilang saat tidak ada jendela di depan (hanya desktop). Penyebabnya, Windows melaporkan desktop sebagai keadaan "sibuk", dan program mengira itu aplikasi layar penuh. Sekarang desktop tidak pernah dianggap layar penuh, dan pulau dimunculkan lagi di atas setelah Win+D.

### Perintah suara: "hai Kapi"

Versi 1.1.1 memperbaiki tiga hal setelah dicoba di laptop: suara pelan sekarang tetap terdengar saat Kapi menunggu perintah, ucapan yang melewati batas waktu tidak lagi dibuang, dan `main.exe` pengalih di rilis Whisper baru tidak lagi dipakai. Ada juga catatan `dengar.log` untuk mencari masalah.

Kapi bisa mendengar perintah lewat mikrofon. Contoh: "hai Kapi, tolong buatkan saya reminder". Kapi menjawab dengan suara, lalu bertanya jam berapa dan untuk apa kalau belum disebut.

Semua ini gratis dan jalan tanpa internet. Suaramu diubah jadi tulisan oleh **Whisper** (whisper.cpp, lisensi MIT) di laptop sendiri. Rekaman disimpan sebentar di folder sementara, lalu dihapus begitu selesai ditulis.

Bawaannya mati. Mikrofon tidak dipakai sama sekali sampai kamu menyalakannya.

#### Cara memasang Whisper

1. Buka https://github.com/ggml-org/whisper.cpp/releases lalu unduh file zip untuk Windows 64-bit dari rilis terbaru (namanya biasanya diawali `whisper-bin-x64`).
2. Buat folder `whisper` di samping `dynamic-island.exe`, lalu ekstrak isi zip ke folder itu. Kapi mencari `whisper-cli.exe` sampai dua tingkat folder di dalamnya, jadi folder `whisper\Release` juga bisa. Di rilis baru ada juga `main.exe` berukuran sekitar 27 KB; itu hanya pengalih ke `whisper-cli.exe` dan tidak dipakai.
3. Buka https://huggingface.co/ggerganov/whisper.cpp/tree/main lalu unduh `ggml-base.bin` (sekitar 142 MB) ke folder `whisper` yang sama.
4. Klik kanan pulau, buka **Kapi**, lalu **Perintah suara**, dan pilih salah satu:
   - **Dengar setelah tombol (Alt+L)**: mikrofon hanya menyala beberapa detik setelah kamu menekan Alt+L.
   - **Selalu tunggu "hai Kapi"**: mikrofon terus menyala dan Kapi menunggu namanya dipanggil.

Pilihan model:

| Model | Ukuran | Catatan |
|---|---|---|
| `ggml-tiny.bin` | 75 MB | Paling cepat, paling sering salah dengar |
| `ggml-base.bin` | 142 MB | Pilihan yang disarankan untuk mulai |
| `ggml-small.bin` | 466 MB | Lebih tepat untuk bahasa Indonesia, tapi lebih lambat |

Jangan pakai model yang namanya berakhiran `.en`, karena model itu hanya mengerti bahasa Inggris. Kalau ada beberapa model di folder, Kapi memilih base, lalu small, lalu tiny.

#### Yang bisa diucapkan

Ucapkan "hai Kapi" lalu perintahnya, atau tekan Alt+L lalu langsung bicara. Kalau kamu hanya bilang "hai Kapi", Kapi menjawab "Ya?" dan menunggu beberapa detik.

- **Pengingat**: "buatkan reminder", "ingatkan jam 8 malam belajar", "ingatkan 15 menit lagi minum air"
- **Jadwal dan catatan**: "jadwal besok", "buat catatan beli galon", "catatan"
- **Membuka**: "buka unduhan", "buka chrome", "cari laporan"
- **Musik**: "putar lagu", "jeda lagu", "lagu berikutnya", "lagu sebelumnya"
- **Volume**: "keraskan suara", "kecilkan suara", "volume 40", "bisukan laptop"
- **Laptop**: "kunci laptop", "screenshot", "baterai", "jam berapa"
- **Internet**: "cari di google resep nasi goreng", "cari di youtube tutorial rust" (membuka browser)
- **Mode dan Kapi**: "mode game", "fokus 25", "ganti baju kerja", "diam", "berhenti dengar"

Semua perintah yang bisa diketik di kotak Tanya Kapi juga bisa diucapkan.

#### Pengaturan di `dynamic-island.ini`

| Pengaturan | Isi | Fungsi |
|---|---|---|
| `dengar` | mati / tombol / selalu | Kapan mikrofon dipakai. Bawaan `mati` |
| `tombol_dengar` | misalnya `Alt+L`, atau `tidak` | Tombol untuk langsung bicara |
| `dengar_saat_game` | ya / tidak | Bawaan `tidak`: Kapi berhenti mendengar di mode game dan layar penuh |
| `bahasa_dengar` | `id`, `en`, dan lainnya | Bahasa ucapanmu untuk Whisper |

#### Kalau Kapi tidak mendengar

Kapi menulis apa yang terjadi di `dengar.log`, di folder yang sama dengan `dynamic-island.exe`. Buka lewat menu **Kapi**, **Perintah suara**, **Buka catatan pendengaran**. Isinya:

- Nama mikrofon yang terpasang, dan program Whisper serta model yang dipakai.
- Seberapa keras suaramu terdengar (dalam persen).
- Perintah yang dikirim ke Whisper, berapa lama Whisper bekerja, dan apa yang ia tulis atau pesan galatnya.

Yang dicek lebih dulu:

1. **Whisper tidak menulis apa pun atau gagal**: pastikan `whisper-cli.exe` ada di folder `whisper` (atau di dalam `whisper\Release`), bersama file `.dll`-nya, dan model `ggml-base.bin` ada di folder yang sama.
2. **"Mikrofon hampir tidak menangkap suara"**: Windows mungkin memakai mikrofon lain sebagai mikrofon utama. Buka Pengaturan, Sistem, Suara, bagian Input, pilih mikrofon yang benar, lalu naikkan volume inputnya. Bicara sambil melihat garis level di sana; garis itu harus bergerak.
3. **Kata panggil tidak dikenali**: di mode selalu, `dengar.log` mencatat tiga kata pertama dari setiap ucapan yang tidak dianggap memanggil Kapi, supaya terlihat bagaimana Whisper menulis "hai Kapi". Coba juga mode tombol (Alt+L), yang tidak butuh kata panggil dan lebih peka terhadap suara pelan.

Ucapanmu hanya dicatat utuh di `dengar.log` kalau Kapi sedang dipanggil atau menunggu perintah. Obrolan lain di ruangan tidak dicatat, kecuali tiga kata pertamanya. File ini tetap di laptopmu, dimulai ulang kalau sudah lebih dari 256 KB, dan boleh dihapus kapan saja.

#### Batasannya, terus terang

- **Fitur pengenal suara bawaan Windows tidak dipakai.** Pengetikan suara Windows belum mendukung bahasa Indonesia dan butuh internet, jadi Kapi memakai Whisper.
- **Ada jeda.** Whisper memuat model setiap kali menulis, jadi perkiraanku jawaban datang sekitar 1 sampai 3 detik setelah kamu selesai bicara, tergantung laptop dan model. Angka ini belum diukur.
- **Bisa salah dengar.** Logat, suara pelan, dan ruangan ramai membuat Whisper salah tulis. Model small lebih tepat daripada base. Kalau perintahnya tidak dimengerti, Kapi menampilkan apa yang ia dengar supaya kamu tahu salahnya di mana.
- **Mode selalu memakai CPU saat ada suara.** Kapi hanya mengirim potongan yang terdengar seperti orang bicara, dan potongan yang lebih dari 7 detik dilewati. Tapi obrolan di ruangan, video, atau musik dari speaker tetap bisa membuat Whisper bekerja sebentar. Kalau terasa berat, pakai mode tombol.
- **Tanda mikrofon.** Selama mikrofon menyala, ada titik oranye kecil di bagian atas pulau. Titiknya berganti warna aksen selama Whisper sedang menulis.
- Kapi tidak mendengarkan dirinya sendiri: selama Kapi bicara, suara dari mikrofon diabaikan.

## Yang baru di tahap 5: baju Kapi

Kapi sekarang punya lima baju, dan setiap baju punya sembilan ekspresi yang sama (santai, berkedip, tidur, bingung, menangis, senang, bernyanyi, kaget, bisu). Saat ganti baju, Kapi melompat kecil. Gambar semua baju ada di `maskot\kapi-baju.png`.

| Baju | Kapan dipakai |
|---|---|
| Hoodie biasa (mint, tempelan `</>`, headphone biru) | Selain situasi di bawah |
| Ngoding (hoodie gelap, tempelan `{ }`, kacamata bundar) | Aplikasi ngoding di depan, misalnya VS Code, Visual Studio, IntelliJ, PyCharm, Android Studio, Windows Terminal |
| Kerja (jas biru tua, kemeja putih, dasi mint, tanpa headphone) | Mode fokus dengan aplikasi kerja, misalnya Word, Excel, PowerPoint, Notion, Obsidian, Figma |
| Game (jaket hitam bergaris neon, headset menyala dengan mikrofon) | Mode game, atau game layar penuh |
| Piyama (piyama bintang dan bulan, topi tidur) | Jam tidur, bawaan 22.00 sampai 05.00 |

Kalau dua situasi terjadi bersamaan, Kapi memilih dengan urutan: game, lalu jam tidur, lalu ngoding, lalu kerja, lalu hoodie biasa. Jadi main game tengah malam tetap memakai baju game, dan ngoding tengah malam memakai piyama.

### Memilih baju sendiri

- Menu **Kapi**, lalu **Baju Kapi**: pilih Otomatis atau salah satu baju. Baju yang dipilih dikunci sampai kamu memilih Otomatis lagi.
- Di kotak Tanya Kapi: `baju` (melihat baju sekarang), `baju ngoding`, `ganti baju kerja`, `baju piyama`, `baju otomatis`.

### Pengaturan baju di `dynamic-island.ini`

| Pengaturan | Isi | Fungsi |
|---|---|---|
| `baju_kapi` | otomatis / biasa / ngoding / kerja / game / tidur | `otomatis` mengikuti mode dan jam, selain itu baju dikunci |
| `jam_baju_tidur` | misalnya `22-5` atau `21.00-05.30`, atau `tidak` | Jam Kapi memakai piyama |

Hanya baju yang sedang dipakai yang dimuat ke memori, jadi pemakaian RAM tidak bertambah. Program jadi sekitar 80 KB lebih besar karena gambar keempat baju baru ikut di dalamnya.

## Yang baru di tahap 4: suara Kapi

Kapi sekarang membacakan sapaan, pengingat, komentar, dan jawaban di kotak Tanya Kapi. Semuanya gratis dan jalan tanpa internet. Mulut Kapi ikut bergerak selama bicara.

### Dari mana suaranya

Kapi mencoba sumber suara dengan urutan ini (pengaturan `mesin_suara = otomatis`):

1. **Rekaman suaramu sendiri** di folder `suara`, kalau ada rekaman untuk jenis kalimat itu.
2. **Piper**, program suara offline gratis, kalau kamu menaruhnya di folder `piper`.
3. **Suara bahasa Indonesia bawaan Windows**.

Kalau tidak ada satu pun, Kapi cukup menulis di gelembung dan sekali memberi tahu cara menambah suara.

### Soal suara perempuan

Aku sudah cek pilihan yang gratis dan offline. Hasilnya:

- **Windows** hanya punya satu suara bahasa Indonesia, yaitu **Andika**, dan suaranya laki-laki. Tidak ada suara perempuan bahasa Indonesia resmi dari Microsoft yang bisa dipakai tanpa internet. Nada bisa dinaikkan dengan `nada_suara = 1.3`, tetapi hasilnya tetap bukan suara perempuan.
- **Piper** punya satu suara bahasa Indonesia, `id_ID-news_tts-medium`. Aku belum bisa memastikan suaranya perempuan atau laki-laki. Data suaranya berlisensi CC BY-NC-SA 4.0, artinya hanya boleh untuk pemakaian pribadi dan tidak boleh untuk komersial. Karena itu suara ini tidak ikut dibagikan di paket ini; kamu bisa mengunduhnya sendiri kalau mau mencoba.
- **Rekaman sendiri** adalah cara paling pasti untuk mendapat suara perempuan. Pakai suaramu sendiri, atau suara orang yang sudah setuju suaranya dipakai.

### Menambah suara Indonesia di Windows

1. Buka **Pengaturan**, lalu **Waktu & bahasa**, lalu **Ucapan** (Speech).
2. Di bagian suara, pilih **Tambahkan suara**, cari **Bahasa Indonesia**, lalu pasang.
3. Ketik `tes suara` di kotak Tanya Kapi.

### Memakai Piper (tidak wajib)

1. Buat folder `piper` di samping `dynamic-island.exe`.
2. Taruh `piper.exe` beserta file pendampingnya di folder itu, dan file suara `.onnx` bersama file `.onnx.json`-nya. Kapi memilih suara yang namanya diawali `id`, atau yang namanya kamu tulis di `nama_suara`.
3. Ketik `tes suara`. Kalau Piper gagal, Kapi memberi tahu lalu memakai suara Windows.

### Rekaman suaramu sendiri

1. Klik kanan pil atau ikon tray, buka menu **Kapi**, lalu **Buka folder rekaman suara**. Folder `suara` dibuat bersama `cara-pakai.txt` yang berisi daftar nama jenis kalimat, misalnya `pagi`, `baterai_lemah`, `jadwal_dekat`.
2. Buat folder dengan nama jenis kalimat, lalu isi dengan rekaman WAV. Contoh: `suara\pagi\1.wav` dan `suara\pagi\2.wav`. Kalau ada lebih dari satu, Kapi memilih salah satu secara acak.
3. Kalau ada file teks dengan nama yang sama (`suara\pagi\1.txt`), tulisan di gelembung memakai isi file itu, supaya sama dengan yang terdengar.
4. Rekam dengan Perekam Suara Windows (atur formatnya ke WAV di pengaturannya) atau Audacity (ekspor sebagai WAV 16-bit).

### Perintah dan menu

- `tes suara`: Kapi bicara sekali untuk mengecek suaranya.
- `suara mati` dan `suara nyala`: mematikan atau menyalakan suara Kapi.
- `ulangi`: membacakan lagi kalimat terakhir.
- `daftar suara`: melihat suara yang terpasang dan yang sedang dipakai.
- Menu Kapi punya **Kapi bersuara** (centang untuk menyalakan) dan **Buka folder rekaman suara**.

### Kapan Kapi diam

Kapi tidak bersuara di mode game, saat aplikasi layar penuh, saat pulau disembunyikan, dan pada jam tanpa suara. Bawaannya jam 22.00 sampai 06.00, jadi kalau kamu mencoba di malam hari, Kapi hanya menulis. `tes suara` dan `ulangi` tetap bersuara kapan saja.

### Pengaturan suara di `dynamic-island.ini`

| Pengaturan | Isi | Fungsi |
|---|---|---|
| `suara_kapi` | ya / tidak | Kapi bicara dengan suara |
| `mesin_suara` | otomatis / rekaman / piper / windows | Sumber suara. `otomatis` memakai urutan di atas |
| `nama_suara` | sebagian nama suara, boleh kosong | Pilih suara tertentu, misalnya `Andika` atau nama file Piper |
| `jenis_suara` | perempuan / laki-laki / bebas | Jenis suara yang diutamakan bila ada lebih dari satu suara Indonesia |
| `kecepatan_suara` | 0.5 sampai 3 | 1 biasa, lebih besar lebih cepat |
| `nada_suara` | 0 sampai 2 | 1 biasa, 1.3 lebih tinggi (hanya suara Windows) |
| `volume_suara` | 0 sampai 100 | Volume suara Kapi saja, tidak mengubah volume laptop |
| `jam_tanpa_suara` | misalnya `22-6` atau `21.00-05.30`, atau `tidak` | Jam Kapi hanya menulis |
| `suara_hanya_pengingat` | ya / tidak | Hanya pengingat dan peringatan penting yang dibacakan |
| `bacakan_jawaban` | ya / tidak | Jawaban di kotak Tanya Kapi ikut dibacakan |

## Yang baru di tahap 3: Kapi, asisten kecil

Kapi tidak memakai AI atau internet. Ia bekerja dengan kalimat dan aturan yang sudah disiapkan, jadi gratis, cepat, dan tidak mengirim apa pun ke mana pun.

**Gelembung bicara.** Saat Kapi ingin bilang sesuatu, pil membesar jadi gelembung: wajah Kapi di kiri, kalimatnya di kanan, kadang dengan tombol jawaban. Gelembung hilang sendiri setelah beberapa detik, tetap terbuka selama kursor ada di atasnya, dan tertutup kalau diklik. Klik Kapi di gelembung untuk membuka kotak Tanya Kapi.

**Komentar otomatis.** Kapi berkomentar saat:

- pertama kali laptop dipakai hari itu (selamat pagi, siang, sore, atau malam), sekalian menyebut jadwal hari ini;
- sekitar 1,5 menit kemudian, menanyakan kabarmu dengan tombol **Baik**, **Biasa aja**, dan **Lagi capek** (sekali sehari, antara jam 6 pagi dan 10 malam);
- laptop sudah dipakai terus 2 jam, lalu tiap 1 jam setelahnya ("Udah 2 jam nih nyala laptopnya"). Hitungan mulai dari nol lagi setelah 5 menit tidak disentuh;
- sudah lewat jam 11 malam (sekali semalam);
- kamu kembali setelah pergi 15 menit atau lebih;
- baterai tinggal 20%, tinggal 10%, charger dicolok, dan baterai penuh;
- kamu mulai ngoding (sekali sehari) atau lagu baru diputar di aplikasi musik (kadang-kadang saja);
- timer fokus atau istirahat selesai.

**Batas komentar.** Paling banyak 4 komentar per jam dengan jeda minimal 8 menit. Kapi diam saat mode game, video atau game layar penuh, timer fokus sedang jalan, pusat kontrol terbuka, atau pulau disembunyikan. Untuk menyuruh Kapi diam: klik kanan pulau, **Kapi**, lalu hapus centang **Kapi boleh berkomentar**, atau ketik `diam` di kotak Tanya Kapi. Pengingat jadwal dan baterai 10% tetap muncul walau Kapi sedang diam.

**Kotak Tanya Kapi.** Tekan **Alt+K** dari mana saja, klik Kapi di pil kecil atau di pusat kontrol, atau pilih **Tanya Kapi** dari menu. Ketik perintah lalu Enter. Esc menutup kotak, begitu juga klik di luar kotak, termasuk klik atau seretan di pulau. Panah atas dan bawah memanggil perintah sebelumnya. Contoh:

| Ketik | Hasilnya |
|---|---|
| `ingatkan 15 menit lagi minum air` | pengingat 15 menit lagi |
| `ingatkan besok jam 8 pagi kuliah PPBO` | pengingat besok 08:00 |
| `ingatkan jam 9 malam telepon ibu` | pengingat 21:00 hari ini |
| `jadwal tiap senin 07:00 upacara` | jadwal setiap Senin (juga `tiap hari`, `hari kerja`) |
| `jadwal`, `jadwal besok`, `semua jadwal` | daftar jadwal bernomor |
| `hapus jadwal 2` | menghapus nomor 2 dari daftar terakhir |
| `catat beli kertas A4` | menyimpan catatan cepat |
| `catatan`, `hapus catatan 1`, `buka catatan` | melihat, menghapus, membuka catatan |
| `buka unduhan`, `buka dokumen`, `buka chrome` | membuka folder atau aplikasi |
| `buka laporan akhir` | mencari file itu lalu membukanya |
| `cari laporan`, lalu `2` | mencari, lalu membuka hasil nomor 2 |
| `fokus 25`, `stop`, `mode game` | timer fokus dan mode |
| `jam berapa`, `hari apa`, `baterai`, `bantuan` | jawaban singkat |

Saat waktu pengingat tiba, Kapi muncul dengan tombol **Oke** dan **Tunda 10 menit**. Kalau kamu ingin diberi tahu sebelumnya, Kapi juga mengabari 10 menit sebelum jadwal (bisa diubah). Pengingat yang terlewat karena laptop mati atau tidur dalam 1 jam terakhir tetap disampaikan saat laptop menyala lagi. Di mode game, pengingat tampil sebentar sebagai tulisan di pil mini. Jadwal berikutnya hari ini juga terlihat di bawah salam di pusat kontrol.

**Membuka file dan folder.** Untuk `buka ...`, Kapi mencari berurutan: folder Windows (dokumen, unduhan, gambar, musik, video, desktop), nama singkat di `pintasan.txt`, aplikasi di pusat kontrol, nama aplikasi umum, lalu file di Desktop, Dokumen, Unduhan, folder di pintasan.txt, dan file yang baru dibuka. Pencarian file berjalan sebentar di latar dan tidak masuk ke folder seperti `node_modules` atau AppData. Kalau hasilnya lebih dari satu, Kapi menampilkan daftar bernomor.

**File Kapi** (semuanya di samping program, bisa dibuka dengan Notepad):

- `jadwal.txt`: satu baris satu jadwal, misalnya `2026-12-24 08:00 Ke gereja`, `harian 21:00 Siapkan tas`, `hari-kerja 06:30 Bangun`, atau `senin 07:00 Upacara`. Jadwal sekali jalan yang sudah lewat lebih dari 7 hari dibersihkan sendiri.
- `catatan.txt`: catatan cepat, satu per baris dengan tanggal dan jam.
- `pintasan.txt`: nama singkatmu sendiri, misalnya `kuliah = D:\Kuliah\Semester 5`, lalu ketik `buka kuliah`.
- `kapi-kata.txt` (tidak wajib): kalimat Kapi buatanmu sendiri, per bagian, misalnya baris `[pagi]` lalu kalimat-kalimatnya. Bagian yang kamu tulis menggantikan kalimat bawaan. `{nama}` diganti nama panggilanmu dari pengaturan. Nama bagian yang bisa dipakai: `pagi`, `siang`, `sore`, `malam`, `jadwal_pagi`, `tanya_kabar`, `kabar_baik`, `kabar_biasa`, `kabar_capek`, `lama`, `begadang`, `kembali`, `baterai_lemah`, `baterai_kritis`, `dicas`, `penuh`, `musik`, `ngoding`, `fokus_selesai`, `istirahat_selesai`, `jadwal_dekat`, `jadwal_sekarang`, `jadwal_terlewat`, `iseng`, `halo`, `terima_kasih`, `kabar_kapi`, `tidak_paham`.
- `kapi-status.txt`: catatan kecil Kapi supaya tidak menyapa dua kali sehari. Boleh dihapus.

**Pengaturan baru** di `dynamic-island.ini`: `komentar_kapi`, `komentar_per_jam`, `nama_panggilan`, `tombol_kapi` (bawaan Alt+K), `ingatkan_istirahat_menit` (bawaan 120, 0 untuk mematikan), `ingatkan_sebelum_menit` (bawaan 10), `tanya_kabar`, `jam_begadang` (bawaan 23), dan `lebar_kapi`.

Sejak tahap 5 Kapi juga berganti baju sesuai mode; lihat bagian tahap 5 di atas.

## Yang baru di tahap 2

- **Pusat kontrol pengganti taskbar.** Klik pil kecil, klik Kapi saat lagu tampil, atau tekan **Alt+`** (tombol di kiri angka 1) dari mana saja. Pil membesar jadi panel 620x320 berisi:
  - Salam, tanggal, jam besar, kapsul status (Wi-Fi, suara, baterai), dan tombol notifikasi.
  - Tombol Start, kotak cari, dan pilihan mode (Otomatis, Biasa, Game, Fokus).
  - Deretan ikon: aplikasi yang disematkan dulu, lalu semua aplikasi yang sedang terbuka. Titik di bawah ikon berarti aplikasinya terbuka, titik biru yang lebih lebar berarti aplikasi itu yang sedang di depan. Kalau ikonnya terlalu banyak, ada tombol halaman berikutnya.
  - Kotak Sistem (CPU, RAM, GPU, dan Wi-Fi), kalender bulan ini, dan kotak Fokus (timer pomodoro dan aplikasi yang paling lama dipakai hari ini).
  - Saat kursor di atas sebuah tombol atau ikon, baris di bawah salam menjelaskan tombol itu, atau judul jendela aplikasinya.
- **Mode game dan mode fokus.** Dengan mode Otomatis (bawaan), pulau memilih sendiri dari aplikasi yang sedang di depan: editor kode, Office, Obsidian, Notion dan Figma membuat mode fokus; aplikasi layar penuh yang bukan browser atau pemutar video dianggap game. Mode juga bisa dipilih sendiri dari pusat kontrol atau menu.
  - Mode game: panel musik tidak terbuka sendiri, Kapi tidak menari, pusat kontrol menutup, dan di atas game layar penuh pulau jadi pil mini (jam, CPU, GPU) yang tembus klik. Titik oranye di pil kecil menandai mode ini.
  - Mode fokus: panel musik tidak terbuka sendiri, titik biru di pil kecil.
- **Timer fokus (pomodoro).** Tekan Mulai di kotak Fokus. Selama timer jalan, pil kecil menampilkan sisa waktu dan lingkaran kemajuan menggantikan jam. Setelah 25 menit, Kapi melompat dan pil memberi tahu waktunya istirahat 5 menit. Lama keduanya bisa diubah.
- **Catat waktu aplikasi.** Pulau menghitung berapa lama tiap aplikasi ada di depan hari ini. Waktu saat laptop didiamkan lebih dari 1 menit tidak dihitung (kecuali video sedang diputar). Datanya hanya disimpan di file `waktu-aplikasi.txt` di folder program, mulai dari nol setiap hari, dan bisa dimatikan.
- **Sembunyikan taskbar Windows (pilihan, mati bawaan).** Di menu pulau ada **Sembunyikan taskbar Windows**. Ini menyalakan pengaturan Windows sendiri "Automatically hide the taskbar", jadi taskbar masih muncul kalau kursor dibawa ke tepi bawah layar. Pengaturan aslinya dicatat dulu, lalu dikembalikan saat pilihan ini dimatikan atau program ditutup.
- **Klik kanan ikon aplikasi** di pusat kontrol untuk menyematkan atau melepasnya, membuka jendela baru, atau menutup semua jendelanya.

## Yang baru di tahap 1

- **Menyesuaikan jendela di bawahnya.** Saat browser atau jendela lain dibesarkan (maximize), pulau menyatu ke bilah tab atau bilah judul: lebih pipih, warnanya ikut warna bilah itu, dan tanpa bayangan, jadi tidak terlihat menimpa. Saat ada jendela biasa di bawahnya, pulau mengecil jadi garis tipis di tepi atas layar. Arahkan kursor ke garis itu untuk membukanya, dan setengah detik setelah kursor pergi ia mengecil lagi.
- **Bisa diseret ke mana saja.** Tahan klik kiri di pulau lalu geser. Pulau menempel pelan ke garis tengah dan tepi layar, bisa pindah ke layar lain, dan tempatnya diingat setelah komputer dinyalakan ulang. Untuk kembali ke tengah atas: klik kanan pulau atau ikon tray, lalu pilih **Kembalikan ke posisi awal**. Menyeret kembali ke dekat tempat awalnya juga mengembalikannya.
- **Tidak lagi menutupi YouTube Shorts.** Panel musik tidak pernah terbuka sendiri untuk video di browser, saat lagu berganti cepat (seperti menggulir Shorts), atau saat ada jendela di bawah pulau. Bawaannya sekarang tidak terbuka sendiri sama sekali (`player_seconds = 0`).
- **Gerakan lebih halus.** Animasi sekarang mengikuti irama layar (60 kali per detik di layar 60 Hz, lebih di layar 120 Hz), dengan gerak pegas yang dihitung dari waktu nyata. Saat tidak ada yang bergerak, program tidak menggambar apa pun.

## Syarat

- Windows 10 versi 1809 ke atas, atau Windows 11, 64-bit.

## Cara pasang

1. Buat folder baru, misalnya `C:\Users\NamaKamu\Apps\DynamicIsland`. Jangan taruh di `C:\Program Files`, karena di sana file pengaturan tidak bisa disimpan.
2. Salin `dynamic-island.exe`, `dynamic-island.ini`, dan `hapus-dynamic-island.bat` ke folder itu.
3. Klik dua kali `dynamic-island.exe`.
4. Kalau muncul layar biru "Windows protected your PC", itu karena program ini belum punya tanda tangan digital. Kalau kamu percaya file ini, klik **More info** lalu **Run anyway**. Kalau ragu, kamu bisa membangun sendiri dari kode di folder `source` (lihat bagian paling bawah).

Pil akan muncul di tengah atas layar, dan ikon pil kecil muncul di system tray (pojok kanan bawah, mungkin di balik tanda panah ^).

## Cara pakai

- **Klik pil kecil**: pusat kontrol terbuka. Ia menutup sendiri saat kamu klik di luarnya, sesaat setelah kursor pergi, saat kamu pindah ke aplikasi lain, atau saat Alt+` ditekan lagi. Pusat kontrol yang terbuka juga bisa diseret seperti pil. Kalau kamu lebih suka cara lama (pil menampilkan hari, tanggal, dan baterai), ubah `klik_pulau = info`.
- **Di pusat kontrol**: klik ikon aplikasi untuk pindah ke sana. Klik ikon aplikasi yang sedang di depan untuk mengecilkannya, sama seperti taskbar. Kalau aplikasi punya beberapa jendela, klik berikutnya pindah ke jendela lainnya. Ikon aplikasi tersemat yang belum terbuka akan membukanya. Tombol Start, cari, status, notifikasi, dan jam membuka bagian Windows yang sama seperti di taskbar. Kotak Sistem membuka Task Manager, kalender membuka kalender Windows.
- **Saat lagu tampil**: klik tombol bulat untuk putar atau jeda, klik tombol mundur atau maju (dua segitiga kecil) untuk lagu sebelumnya atau berikutnya. Klik tengah (tombol scroll) di mana saja pada pil juga melompat ke lagu berikutnya.
- **Panel musik**: diamkan kursor sebentar di atas pil lagu, atau klik judul lagunya, dan pil membesar jadi panel. Isinya gambar album di kiri, judul dan penyanyi, batang kecil yang bergerak di kanan atas, batang progres dengan waktu berjalan dan sisa waktu, serta tombol mundur, putar/jeda, dan maju yang besar. Klik batang progres untuk loncat ke bagian lagu itu. Klik gambar album atau judul untuk menutup panel. Panel menutup sendiri sesaat setelah kursor pergi. Panel tidak terbuka sendiri saat lagu berganti, kecuali kamu mengisi `player_seconds`, dan itu pun tidak untuk video di browser.
- **Putar roda mouse di atas pil**: volume naik atau turun 2% per putaran, dan pil volume muncul. Kalau panel musik sedang terbuka, batang volume muncul di dalam panel menggantikan batang progres sebentar.
- **Saat pil volume tampil**: klik di batang volume untuk langsung memilih tingkat volume, klik ikon speaker atau Kapi untuk membisukan atau menyalakan suara.
- **Kursor di atas pil**: tepi pil menyala biru dan Kapi memandang bingung dengan tanda tanya. Pil tetap bisa diklik.
- **Seret pil**: tahan klik kiri lalu geser sedikit (lebih dari sekitar 6 piksel), dan pil ikut kursor. Klik biasa tetap jadi klik, karena seretan baru dimulai setelah kursor bergeser.
- **Klik kanan pil, atau klik ikon di system tray**: buka menu (Buka pusat kontrol, Mode, Sembunyikan taskbar Windows, Sembunyikan, Kembalikan ke posisi awal, Buka pengaturan, Muat ulang pengaturan, Keluar).
- Pil bersembunyi sendiri saat ada aplikasi layar penuh, seperti video layar penuh atau presentasi. Di game layar penuh dengan mode game, pil berubah jadi pil mini yang tembus klik (bisa dimatikan dengan `pil_game = tidak`).

Karena pil bisa diklik, bagian layar tepat di bawah pil tidak bisa diklik selama pil tampil. Dengan `adapt = pintar` (bawaan), pil di atas jendela biasa hanya berupa garis tipis. Di bilah tab browser yang dibesarkan, pil tetap menempati bagian tengah bilah itu. Kalau tabmu banyak sampai ke tengah, pilih `adapt = sisihkan`, atau seret pulau ke tempat lain, atau ubah `hover = pudar`. Dengan pilihan itu, pil kecil jadi samar dan klik menembus ke jendela di belakangnya saat kursor lewat.

## Kapi, maskotnya

Kapi (dari Sungai Kapuas) adalah karakter chibi yang dibuat khusus untuk program ini: rambut bob biru tua dengan sejumput rambut mencuat, mata cokelat keemasan, headphone biru, jepit rambut dari bulu ekor enggang khas Kalimantan, dan hoodie mint dengan tempelan `</>`. Kapi duduk di tepi bawah pil dan mengintip ke atas.

Wajahnya punya sembilan ekspresi, digambar dulu dalam satu gambar kecil (864x96 piksel, sekitar 25 KB) yang ikut di dalam program:

- Santai saat diam, dan berkedip sendiri setiap beberapa detik.
- Tertidur (dengan "z z") setelah 2 menit tidak ada apa-apa, lalu bangun saat kursor datang, volume berubah, atau lagu diputar.
- Bingung dengan tanda tanya saat kursor di atas pil kecil.
- Menangis saat baterai tinggal 20% ke bawah dan tidak dicas.
- Senang saat pil diklik dan saat info tanggal muncul.
- Bergoyang, bergantian senang dan bernyanyi, saat lagu diputar.
- Kaget sebentar saat volume diubah, dan diam dengan mata terpejam saat suara dibisukan.

Gambar besar setiap ekspresi, gambar kelima bajunya (`kapi-baju.png`), dan skrip pembuatnya ada di folder `maskot`. Skrip `kapi.py` membuat gambar SVG untuk setiap baju dan ekspresi.

Info lagu dan gambar album diambil dari kontrol media Windows, jadi berlaku untuk Spotify, YouTube di Chrome atau Edge, aplikasi Media Player, dan aplikasi lain yang muncul di panel media Windows.

## Mengubah pengaturan

Buka menu lalu pilih **Buka pengaturan**, atau buka `dynamic-island.ini` dengan Notepad. Ubah nilainya lalu simpan (Ctrl+S). Program memakai pengaturan baru dalam 2 detik, tanpa perlu ditutup.

| Pengaturan | Isi | Fungsi |
|---|---|---|
| `position` | tengah / kiri / kanan | Letak awal pil di atas layar (setelah diseret, tempat seretan yang dipakai) |
| `offset_x`, `offset_y` | angka piksel | Geser pil ke samping dan dari tepi atas |
| `compact_width`, `compact_height` | angka piksel | Ukuran pil kecil |
| `media_width`, `media_height` | angka piksel | Ukuran pil saat lagu diputar |
| `volume_width` | angka piksel | Lebar pil volume |
| `info_width` | angka piksel | Lebar pil info (tanggal dan baterai) |
| `player_width`, `player_height` | angka piksel | Ukuran panel musik |
| `player_radius` | angka piksel | Kelengkungan sudut panel musik (0 = kotak) |
| `background`, `text_color`, `accent_color` | #RRGGBB | Warna pil, tulisan, dan tombol/batang |
| `battery_low_color`, `charging_color` | #RRGGBB | Warna baterai lemah (20% ke bawah) dan saat dicas |
| `opacity` | 10 sampai 100 | Ketebalan pil dalam persen |
| `border` | ya / tidak | Garis tipis di tepi pil supaya terlihat di atas jendela gelap |
| `shadow` | ya / tidak | Bayangan lembut di bawah pil. Bayangan tipis ini ikut menangkap klik sampai sekitar 10 piksel di sekeliling pil |
| `font`, `font_size` | nama huruf, angka | Jenis dan ukuran huruf |
| `show_clock`, `show_battery`, `show_battery_percent`, `show_media`, `show_volume` | ya / tidak | Nyalakan atau matikan tiap bagian |
| `clock_24h`, `show_seconds` | ya / tidak | Format jam |
| `volume_seconds` | angka detik | Lama pil volume tampil |
| `media_paused_seconds` | angka detik | Lama pil lagu tetap terbuka setelah dijeda |
| `info_seconds` | angka detik | Lama pil info tampil setelah pil kecil diklik |
| `player` | arahkan / klik / selalu / tidak | Kapan panel musik terbuka. `selalu` meniru contoh gambar, tetapi panel menutupi tab dan judul jendela di bawahnya selama lagu diputar |
| `player_seconds` | angka detik | Lama panel terbuka sendiri saat lagu baru mulai. Bawaan 0 (tidak). Tidak berlaku untuk video di browser dan lagu yang berganti cepat |
| `show_album_art` | ya / tidak | Tampilkan gambar album (kalau tidak ada, muncul kotak warna dengan not balok) |
| `show_mascot` | ya / tidak | Tampilkan Kapi |
| `mascot_dance` | ya / tidak | Kapi bergoyang mengikuti lagu |
| `mascot_fps` | 10 sampai 240 | Berapa kali per detik Kapi digambar saat bergoyang. 60 paling halus, 30 lebih hemat baterai |
| `adapt` | pintar / sisihkan / tidak | Cara pulau menyesuaikan jendela. `pintar`: menyatu ke bilah tab atau judul jendela yang dibesarkan, dan jadi garis tipis di atas jendela biasa. `sisihkan`: sisakan pita kosong di atas layar khusus untuk pulau, jadi jendela yang dibesarkan mulai di bawahnya (layar kerja sedikit lebih pendek). `tidak`: selalu mengambang |
| `warna_ikut_jendela` | ya / tidak | Saat menyatu ke bilah judul, ambil warna bilah itu |
| `hide_in_fullscreen` | ya / tidak | Sembunyi saat aplikasi layar penuh |
| `hover` | interaktif / pudar / tidak | Reaksi saat kursor di atas pil (lihat bagian Cara pakai) |
| `scroll_volume` | ya / tidak | Ubah volume dengan roda mouse di atas pil |
| `click_through` | ya / tidak | Semua klik selalu menembus pil (kontrol hanya lewat ikon tray) |
| `animation` | ya / tidak | Animasi melebar dan mengecil |
| `start_with_windows` | ya / tidak | Jalan otomatis saat Windows menyala |
| `klik_pulau` | pusat / info | Klik pil kecil membuka pusat kontrol, atau menampilkan tanggal dan baterai seperti dulu |
| `tombol_pusat` | misalnya Alt+` atau Ctrl+Alt+Space, atau tidak | Tombol pintas pusat kontrol. Harus ada minimal satu dari Alt, Ctrl, Shift, Win. Kalau sudah dipakai program lain, pil memberi tahu |
| `pusat_lebar`, `pusat_tinggi` | angka piksel | Ukuran pusat kontrol (bawaan 620 dan 320) |
| `sematkan` | alamat program atau shortcut, dipisah `;` | Aplikasi yang selalu ada di pusat kontrol. Lebih mudah lewat klik kanan ikon, Sematkan |
| `sembunyikan_taskbar` | ya / tidak | Sembunyikan taskbar Windows otomatis (lihat bagian Taskbar Windows) |
| `mode` | otomatis / biasa / game / fokus | Mode pulau |
| `aplikasi_game` | nama file exe, dipisah `;` | Aplikasi yang selalu dianggap game, juga saat tidak layar penuh |
| `aplikasi_fokus` | nama file exe, dipisah `;` | Aplikasi yang membuat mode fokus. Sudah berisi editor kode, Office, Obsidian, Notion, Figma, dan Windows Terminal |
| `pil_game` | ya / tidak | Pil mini di atas game layar penuh |
| `fokus_menit`, `istirahat_menit` | angka menit | Lama sesi fokus dan istirahat |
| `catat_waktu_aplikasi` | ya / tidak | Hitung waktu pemakaian aplikasi hari ini |

Ukuran ditulis untuk skala tampilan 100%. Kalau laptop kamu memakai skala 125% atau 150%, program memperbesarnya sendiri.

Tempat pulau setelah diseret disimpan di registry Windows (`HKEY_CURRENT_USER\Software\DynamicIslandRingan`, nilai `Posisi`), bukan di file pengaturan. **Kembalikan ke posisi awal** menghapus nilai itu. Kalau layar tempat pulau berada dicabut, pulau kembali ke layar utama.

Kalau pengaturan jadi berantakan, hapus `dynamic-island.ini` lalu jalankan ulang program. File baru dengan nilai awal akan dibuat lagi.

## Taskbar Windows

Pusat kontrol bisa dipakai sambil taskbar tetap ada. Kalau ingin layar lebih lega, pilih **Sembunyikan taskbar Windows** di menu pulau (atau `sembunyikan_taskbar = ya`). Taskbar tidak dihapus, hanya disembunyikan otomatis oleh Windows sendiri, jadi ia muncul lagi kalau kursor dibawa ke tepi bawah layar.

Pengaturan taskbar sebelumnya dicatat di registry (`HKEY_CURRENT_USER\Software\DynamicIslandRingan`, nilai `TaskbarAsli`) lalu dikembalikan saat pilihan ini dimatikan, saat program ditutup lewat Keluar, saat Windows dimatikan, dan saat `hapus-dynamic-island.bat` dijalankan. Kalau program berhenti mendadak, taskbar dikembalikan saat program dijalankan lagi dengan pilihan ini mati.

Kalau taskbar tetap tersembunyi karena sebab apa pun, kembalikan lewat Windows: klik kanan ruang kosong di desktop, **Personalize**, **Taskbar**, **Taskbar behaviors**, lalu matikan **Automatically hide the taskbar**. Di Windows 10 namanya **Automatically hide the taskbar in desktop mode**.

Beberapa hal tetap hanya bisa lewat taskbar atau tombol Windows, karena Windows tidak membukanya untuk program lain: ikon di system tray (pojok kanan bawah), pratinjau jendela saat kursor di atas ikon, daftar file terakhir (jump list), dan lencana jumlah pesan di ikon. Aplikasi dari Microsoft Store kadang tampil dengan ikon jendelanya saja dan belum bisa disematkan.

## Jalan otomatis saat Windows menyala

Ubah `start_with_windows = ya` lalu simpan. Program menambahkan dirinya ke daftar aplikasi startup akun kamu (bisa dilihat di Task Manager, tab Startup apps). Untuk mematikannya, ubah lagi ke `tidak` dan simpan.

Kalau folder program dipindah, jalankan exe dari lokasi baru sekali supaya alamatnya diperbarui.

## Menghentikan dan menghapus

1. Klik dua kali `hapus-dynamic-island.bat`. File ini menutup program, mengembalikan pengaturan taskbar Windows, menghapus tempat pulau yang tersimpan, dan menghapusnya dari daftar startup.
2. Hapus folder program.

Kalau hanya ingin menutup sementara, pilih **Keluar** di menu.

## Yang belum diuji

Program ini dibuat dan dikompilasi di komputer Linux, jadi belum pernah dijalankan di Windows sungguhan. Kodenya sudah dicek dengan teliti dan berhasil dikompilasi tanpa peringatan, dan tes pengaturannya lolos, tetapi hal berikut belum terlihat langsung:

- Tampilan pil (posisi, ukuran huruf, bentuk ikon baterai dan volume, bayangan, dan Kapi di dalam pil), termasuk apakah gambar Kapi terbuka dengan benar saat program mulai. Kalau gambarnya gagal dibuka, pil tetap jalan tanpa Kapi.
- Animasi berubah bentuk yang baru (sedikit memantul) dan isi yang muncul pelan-pelan.
- Roda mouse di atas pil. Ini bergantung pada pengaturan Windows "Scroll inactive windows when I hover over them" (biasanya sudah menyala).
- Tombol lagu sebelumnya. Beberapa aplikasi tidak mendukungnya lewat kontrol media Windows.
- Info lagu dari Spotify, browser, dan aplikasi lain.
- Panel musik: gambar album, batang progres, dan loncat ke bagian lagu. Banyak browser tidak memberi panjang lagu ke Windows. Kalau begitu, panel menampilkan garis tipis tanpa waktu, bukan angka yang salah. Gambar album juga bergantung pada aplikasinya, dan kalau tidak ada, panel memakai kotak warna.
- Membuka panel saat kursor diam di atas pil lagu, dan menutupnya saat kursor pergi.
- Deteksi layar penuh di game dan video.
- Menyatu ke bilah tab dan bilah judul: tinggi bilah dan warnanya ditebak dari jendela (bilah tab Chrome, Edge, dan Firefox dianggap 40 piksel pada skala 100%). Di aplikasi dengan bilah judul buatan sendiri, tebakan ini bisa meleset beberapa piksel.
- Garis tipis saat ada jendela biasa di bawah pulau, dan membukanya dengan kursor.
- `adapt = sisihkan`: jendela yang dibesarkan seharusnya mulai di bawah pita pulau.
- Menyeret pulau, menempel ke tepi, pindah ke layar lain dengan skala berbeda, dan mengingat tempatnya.
- Game layar penuh "eksklusif" tidak bisa ditimpa program apa pun, jadi pulau memang tidak tampil di sana.
- Pusat kontrol: ikon aplikasi (diambil dari Windows, ukuran dan ketajamannya bisa berbeda antar aplikasi), urutan jendela, pindah dan mengecilkan aplikasi, dan menyematkan lewat shortcut.
- Windows kadang menolak memindahkan aplikasi ke depan bila program lain yang meminta. Klik di pusat kontrol biasanya diizinkan, tetapi belum terlihat langsung.
- Tombol Start, cari, status, notifikasi, dan kalender dikirim sebagai tombol keyboard Windows (Win, Win+S, Win+A, Win+N, Win+Alt+D). Win+N hanya ada di Windows 11; di Windows 10 tombol notifikasi membuka Action Center.
- Angka GPU dibaca dari penghitung kinerja Windows (sama seperti Task Manager). Di beberapa laptop angka ini kosong. Wi-Fi butuh layanan WLAN Windows, yang ada di semua laptop dengan Wi-Fi.
- Menyembunyikan taskbar memakai perintah Windows yang resmi tetapi lama. Di Windows 11 perintah ini dilaporkan masih jalan, tetapi belum kami lihat sendiri. Kalau tidak bekerja, taskbar tetap tampil dan tidak ada yang rusak.
- Tebakan mode game otomatis: game berjendela (tidak layar penuh) tidak terdeteksi sampai namanya ditulis di `aplikasi_game`.
- Kapi sebagai asisten: kotak Tanya Kapi (letak, huruf, fokus ke kotak ketik saat dibuka lewat Alt+K), tinggi gelembung untuk kalimat panjang, tombol di gelembung, dan pencarian file. Aturan jadwal, pengingat, dan cara membaca perintah sudah dites di komputer kami, tetapi tampilannya belum terlihat langsung.
- Hitungan "sudah lama nyala" memakai waktu terakhir keyboard atau mouse disentuh. Video yang sedang diputar dihitung sebagai dipakai.
- Alt+K bisa bentrok dengan tombol pintas di aplikasi lain. Kalau bentrok, Kapi memberi tahu dan kamu bisa menggantinya di `tombol_kapi`.
- Baju Kapi (tahap 5): gambar baju sudah dicek di komputer kami pada ukuran aslinya, tetapi belum terlihat di pil sungguhan. Perpindahan baju dicek setiap 2 detik, jadi baju bisa terlambat sebentar setelah kamu pindah aplikasi. Baju kerja hanya muncul di mode fokus; kalau mode diatur ke Biasa, Word dan Excel tetap memakai hoodie biasa.
- Suara Kapi (tahap 4): suara Windows dibuat lewat fitur ucapan Windows lalu diputar langsung dari memori, volumenya diatur khusus untuk Kapi, dan mulutnya ikut bergerak. Ini belum terdengar langsung. Perintah Piper ditulis untuk `piper.exe` versi rilis Windows yang lama; versi lain bisa memakai nama pilihan yang berbeda. Rekaman harus berformat WAV biasa (PCM); MP3 atau M4A tidak diputar.
- Pemakaian RAM dan CPU. Perkiraannya sekitar 12 sampai 25 MB RAM (naik sedikit saat Kapi bicara), CPU hampir 0% saat diam (tidak ada yang digambar), dan beberapa persen dari satu inti hanya selama animasi atau saat Kapi bergoyang mengikuti lagu. Saat pusat kontrol terbuka, daftar aplikasi dan angka sistem dibaca sekali tiap 1 sampai 2 detik; saat tertutup, pembacanya berhenti. Angka ini belum diukur.

- Versi 1.1: gerakan yang lebih halus dan pulau di desktop sudah dicek lewat kode dan berhasil dikompilasi, tetapi belum terlihat di layar sungguhan. Penyebab pulau hilang di desktop adalah tebakanku dari cara kerja Windows, jadi bisa saja masih ada penyebab lain.
- Perintah suara (versi 1.1): membuka mikrofon, memotong bagian yang berisi ucapan, menjalankan Whisper, dan titik tanda mikrofon belum dicoba di Windows sungguhan. Cara membaca perintah dari kalimat dan pemotong ucapan sudah dites di komputer kami. Nama file zip Whisper di halaman rilisnya bisa berbeda dari contoh di panduan ini, dan Whisper versi lain bisa saja memakai pilihan perintah yang berbeda.

Kalau ada yang aneh, misalnya pil tidak muncul, posisi meleset, atau info lagu tidak tampil, kabari saja apa yang terlihat.

## Membangun sendiri dari kode (opsional)

Kode lengkapnya ada di folder `source` (di paket siap pakai) atau di folder utama repositori GitHub.

Di Windows:

1. Pasang Rust dari rustup.rs (pilih pilihan bawaan, yang juga meminta Visual Studio Build Tools).
2. Buka Command Prompt di folder kode, lalu jalankan:

```
cargo build --release
```

3. Hasilnya ada di `target\release\dynamic-island.exe` di folder kode.

Dari Linux (cara file exe ini dibuat):

```
rustup target add x86_64-pc-windows-gnu
sudo apt install gcc-mingw-w64-x86-64
cargo build --release --target x86_64-pc-windows-gnu
```
