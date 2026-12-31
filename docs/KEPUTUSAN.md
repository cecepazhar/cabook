# Keputusan

## Rencana yang disetujui pemilik (2026-12-28)

Balasan pemilik, persis: "lanjutkan"

1. Repo `cabook`: kode lama disimpan di branch `arsip/v0.1.1`, isi `main` diganti, push ke `main` tiap gerbang lulus. Repo publik.
2. Edisi berbayar: `cabook-editions` belum ada, disimpan lokal di `C:\Product\cabook-editions`, tidak di-push.
3. CACalm: branch `feat/remote-control`, tanpa rilis.
4. GCC: branch `feat/cabook-license`, commit lokal, tanpa push dan deploy.
5. Kunci penandatangan di `%USERPROFILE%\.cabook-keys\`.
6. Pasang: `jsonschema`, dependensi proyek, dan bila belum ada `tauri-driver` serta `msedgedriver` (resmi Microsoft).
7. Kisah, kajian, dan doa disembunyikan sampai pemilik menandai disetujui.
8. Ramadan dulu, lalu tiga edisi lain.

Tidak dilakukan: deploy, rilis, tag, belanja, kirim pesan, ubah `caframework` dan `caui`.

## Pilihan tanpa bertanya
- Dokumen internal framework (`IDEA.md`, `PRD_AUDIT.md`, `STATUS.md`, `.cabook.yaml`) tidak disalin ke repo publik CABook.
- `app.toml` lolos `validate` tanpa perubahan.
- Workflow macOS dan release otomatis dihapus: rilis 1.0 hanya Windows dan agent tidak merilis.
- Variabel folder data untuk tes adalah `CABOOK_DATA_DIR` (generator mengganti awalan `CAF`).
- `tests/vectors/kasus-ringkasan.json` di repo publik hanya berisi angka harapan dan kunci baris, mengikuti task 0.8. Isi edisi tidak disalin.
- Tes framework untuk modul yang dimatikan (pro, integrations) diberi syarat fitur, tidak dihapus.
- `tests/vectors/` dikecualikan dari cek konten berbayar: berisi rumus yang juga dipakai edisi (task 0.8 meminta menyalinnya).

## 2026-12-28: bukti dan penjaga repo

- `docs/bukti/` disimpan di mesin ini saja dan tidak lagi dilacak git. Penjaga `repository_hygiene` dan aturan 4 di `AGENTS.md` melarang bukti dan berkas `.log` di repo publik. Log yang sudah ikut commit lokal sebelumnya tetap ada di riwayat (riwayat tidak ditulis ulang).
- Penjaga `genericity` kini menganggap `crates/caf-core/src/generated/` sebagai berkas produk, sama seperti `frontend/src/lib/generated/`: isinya disalin dari `app.toml`.
- `new-app`: variabel `..._DATA_DIR` diturunkan dari `code`, bukan dari slug (perbaikan yang perlu dibawa ke CAFramework).

## 2026-12-28: fase 3 dan 4

- Tes UI memakai protokol debug WebView2 (CDP) lewat `tests-ui/cdp.mjs` dengan Node bawaan, bukan tauri-driver dan msedgedriver. Tidak ada unduhan tambahan dan tesnya mengendalikan aplikasi yang sebenarnya. Aplikasi uji memakai folder data dan folder WebView2 sementara.
- Halaman hanya memuat baris harian dalam jendela yang bisa dipakai agregatnya (ditambah 7 hari). Blok dengan jendela `book` memuat semuanya. Tes `loading_only_the_needed_days_shows_what_loading_everything_shows` menjaganya.
- Key paket yang hilang pada versi baru tetapi sudah berisi ditampilkan sebagai item tersembunyi dengan nama key-nya.
- Dependensi baru: `@fontsource/amiri` (OFL-1.1, font Arab), `axe-core` (MPL-2.0, hanya untuk tes aksesibilitas).


## Lisensi di GCC (fase 6)

- Kembali ke komputer yang sama setelah deaktivasi tidak memakai jatah pindah.
- Reset oleh admin tidak memakai jatah pindah, dan komputer lama diberi tahu `device_released` saat verifikasi.
- Branch GCC dikerjakan di worktree `C:\Product\gcc-cabook-license` karena folder `C:\Product\gcc` berisi perubahan Anda yang belum di-commit.
- Build rilis wajib diberi `CA_LICENSE_PUBKEY_V1` (public key produksi GCC). `CABOOK_TEST_BUILD=1` hanya untuk uji lokal.

## Cadangan dan kunci (fase 7)

- Pemulihan mengganti isi basis data, bukan berkasnya, sehingga skema tetap yang terbaru. Cadangan dari versi lebih baru ditolak.
- Token lisensi, jam lisensi, daftar paket terpasang, dan pengaturan cadangan komputer ini tidak pernah ikut.
- Cadangan mingguan menyimpan kunci turunan (bukan kata sandi) di dalam basis data terenkripsi.
- Tab "Cadangkan & Pulihkan" bawaan kerangka diganti dengan milik CABook.
- Uji gerbang 7 memakai empat buku dengan kunci edisi berbeda di inti; uji dengan empat edisi asli menunggu fase 11. Dialog pilih berkas tidak diklik otomatis, perintah di baliknya yang dipanggil.

## Koreksi awal bulan hijriah (fase 8)

- Bila awal bulan digeser dan panjang bulan itu menjadi 28 atau 31 hari, bulan-bulan perkiraan sesudahnya ikut bergeser sehari sampai panjangnya 29 atau 30. Tanpa ini, Ramadan 1448 tidak bisa dikoreksi ke arah mana pun. Bulan sebelumnya tetap tidak boleh berubah panjang di luar 29 atau 30. Tidak ada vektor uji yang diubah.
- Akibatnya 1 Syawal dan bulan sesudahnya bisa ikut bergeser sehari. Isian tidak pindah karena memakai kunci hijriah. Pemilik perlu memastikan perilaku ini sesuai maunya.

## Pembaca PDF dan CACalm (fase 9)

- Satu halaman (atau dua berdampingan) per layar, bukan gulir bersambung, agar memori stabil.
- Tidak ada lapisan anotasi dan sandbox skrip, sehingga JavaScript di PDF tidak pernah jalan; tautan di dalam PDF juga tidak bisa diklik.
- "Hapus dari daftar" tidak menghapus salinan PDF maupun catatan; menambahkan berkas yang sama mengembalikannya.
- CACalm memakai jalur tombol media yang sudah ada. Skema didaftarkan lewat konfigurasi bundler dan manifest MSIX tanpa tauri-plugin-deep-link; argumen dicocokkan persis.
- CACalm 1.1.15 di branch feat/remote-control belum pernah dibangun menjadi installer. Bagian frontend-nya BELUM DIVERIFIKASI (tanpa node_modules di worktree).

## Hana (fase 10)

- Tombol "Hana AI" dan panel obrolan bawaan kerangka dihapus, begitu juga formulir AI-nya di Pengaturan; digantikan widget dan halaman "Yang Hana ingat".
- Kalimat tanpa AI hanya Bahasa Indonesia. Bila ragu, Hana menjawab tidak paham, bukan menebak.
- Bila sebuah blok per orang dan bukunya hanya punya satu orang, orang itu dipakai tanpa bertanya.
- Penyedia "komputer ini" (localhost) tidak meminta persetujuan kirim; penyedia internet meminta sekali per alamat. Kunci API tidak ikut cadangan dan dihapus bila alamatnya diganti.
- Jumlah centang untuk beberapa orang dijumlahkan dan ditulis "(dijumlahkan)".
- Langkah "batalkan" hanya berlaku selama aplikasi terbuka, paling lama satu jam.

## Tiga edisi lain (fase 11)

- Putusan gerbang 11 (build debug, kunci lisensi uji): financial LULUS, agenda LULUS, anak LULUS, ramadan LULUS, bundel LULUS. Diulang pada build rilis di fase 12.
- `show_if` pada kolom sekarang dipatuhi saat menghitung: nilai tetap disimpan, tetapi tidak ikut jumlah bila kolomnya tidak berlaku. Tampilan masih memperlihatkan kedua kolom bersyarat.
- Grafik per tanggal catatan hanya memuat tanggal yang punya catatan (sebelumnya satu baris per hari selama 10 tahun; cetak Ukuran 204 halaman).
- Satu kali jalan gate11 gagal karena jendela aplikasi tertutup saat uji 500 transaksi. Tidak ada catatan crash di Windows; sebabnya TIDAK DIKETAHUI. Jalan berikutnya lulus, dan uji sekarang mencatat bila aplikasi berhenti sendiri.
- `tauri build` tidak membangun frontend; jalankan `npm --prefix frontend run build` sebelum membangun aplikasi.

## Rilis (fase 12)

- Updater dimatikan (`updater = false`): tidak ada server pembaruan, dan alamat contoh tidak boleh ikut terkirim.
- Menu kerangka yang tidak bekerja disembunyikan lewat tanda modul, bukan dihapus.
- Kunci awal basis data diserialkan, dan migrasi memakai transaksi `Immediate`: dua pembukaan serentak pada jalan pertama sebelumnya gagal.
- Installer NSIS per pengguna. Teks Indonesia ada di `crates/caf-app/nsis/Indonesian.nsh` karena Tauri tidak menyediakannya.
- Edisi berbayar ikut installer sebagai paket bertanda tangan, lewat skrip di repo privat. Repo publik tidak memuatnya.
- Nama, catatan PDF, dan ingatan Hana disimpan lewat antrean simpan saat diketik.
- Format paket edisi mendapat kolom opsional `today_off_season` (disetujui pemilik 29-12-2026). `min_engine` tetap 1 karena belum ada rilis. Skema di folder catatan belum saya ubah; salinan yang berlaku ada di `skema/edition.schema.json`.
- Tabel tanpa pemilih orang sekarang dihitung per orang lewat kolom bertipe `person`.
- Menjelang awal puasa, Hari Ini menampilkan tiga pilihan (maju 1 hari, sesuai perkiraan, mundur 1 hari) dan menyimpan pilihan lewat `set_month_start`.
- Kolom atau isian dengan `show_if` kini disembunyikan di tampilan saat syaratnya tidak terpenuhi; nilainya tetap tersimpan. Tautan ke Pengaturan tetap ada di samping tiga tombol awal puasa.
- Penerbit Windows diisi `Fathforce Studio` lewat `bundle.publisher` di `crates/caf-app/tauri.conf.json`.
