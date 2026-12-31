# Laporan akhir CABook 1.0 (29-12-2026)

## 1. Kesimpulan

CABook 1.0 adalah **kandidat rilis, menunggu uji pemilik**. Core dan keempat edisi terbangun, gerbang lulus di repo utama dan di klon bersih, dan `main` sudah di-push. **Keluarga belum bisa mulai menguji edisi Ramadan berbayar**, karena itu butuh kunci publik produksi, GCC yang sudah di-deploy, dan SKU terdaftar.

## 2. Gerbang per fase

Bukti disimpan di `docs/bukti/` di PC ini saja (tidak ikut git).

| Fase | Isi | Hasil | Bukti (`docs/bukti/`) |
|---|---|---|---|
| 0 | Fondasi | Lulus | fase-0 |
| 1 | Format edisi | Lulus | fase-1 |
| 2 | Basis data | Lulus | fase-2 |
| 3 | Mesin hitung | Lulus | fase-3 |
| 4 | Tampilan dan alur harian | Lulus; bacaan agama belum diuji dengan isi yang disetujui | fase-4 |
| 5 | Cetak dan ekspor | Lulus | fase-5 |
| 6 | Lisensi | Lulus terhadap server tiruan | fase-6 |
| 7 | Cadangan dan kunci | Lulus | fase-7 |
| 8 | Gerbang Ramadan | Lulus di build debug | fase-8 |
| 9 | Pembaca PDF dan CACalm | Lulus; CACalm terpasang belum diuji | fase-9 |
| 10 | Hana | Lulus; model AI asli belum diuji | fase-10 |
| 11 | Tiga edisi lain | Lulus di build debug | fase-11 |
| 12 | Rilis | Lulus, kecuali profil Windows bersih | fase-12 |

## 3. Edisi

| Edisi | Uji di aplikasi | Halaman tercetak | Yang menahan penjualan |
|---|---|---|---|
| Ramadan | Lulus (30 hari, 8 orang, jam tiruan) | 20 | 34 isi agama draf, lisensi produksi |
| Financial | Lulus (500 transaksi cocok dengan CSV) | 15 | Lisensi produksi |
| Agenda | Lulus (sepuluh tahun, tahun kabisat) | 11 | Lisensi produksi |
| Anak | Lulus (enam anak, tanpa penilaian tumbuh kembang) | 11 | Lisensi produksi |
| Bundel | Lulus (satu kunci, satu cadangan, pulih di folder kosong) | | SKU bundel di toko |

## 4. Pasang dan coba

**Installer uji** (7,3 MB, per pengguna, Indonesia dan Inggris):
`C:\Product\cabook-editions\dist\CABook_0.1.1-dev_x64-setup-UJI.exe`

Jangan dibagikan: installer ini percaya pada kunci lisensi uji. Ia **tidak bisa mengaktifkan** edisi berbayar, jadi yang bisa dicoba hanya fitur gratis, edisi contoh, dan pratinjau.

**Mencoba edisi berbayar** (build debug, data di folder sementara), dari `C:\Product\cabook-editions`:

```powershell
node tests/coba.mjs 2027-02-10T20:00:00
```

Di aplikasi, aktivasi dengan kunci `TEST-BDL-0001`. Tanggal di perintah membuat aplikasi menganggap hari itu Ramadan.

**Membangun ulang installer uji:**

```powershell
powershell -ExecutionPolicy Bypass -File release/build.ps1 -Test
```

Installer jual dibangun tanpa `-Test`, dengan `CA_LICENSE_PUBKEY_V1` berisi kunci publik produksi.

## 5. Belum selesai atau belum diverifikasi

- **F-13 animasi Hana belum ada** (tidak ada aset).
- **Profil Windows bersih:** BELUM DIVERIFIKASI, tidak bisa dibuat dari sini.
- **Pembaruan dari versi sebelumnya:** yang diuji hanya memasang ulang installer yang sama di atasnya; data tetap ada.
- **Gerbang edisi di build rilis:** BELUM DIVERIFIKASI. Build rilis sengaja mengabaikan jam tiruan dan server uji, jadi fase 8 dan 11 hanya diuji di build debug.
- **GCC produksi, model AI asli, CACalm terpasang (NSIS dan MSIX), perubahan frontend di repo cacalm:** BELUM DIVERIFIKASI.
- **"Semua alur tanpa mouse":** BELUM DIVERIFIKASI; yang diuji alur isi harian dan pemeriksaan axe.
- **Memori:** 90 MB private working set; bila halaman bersama ikut dijumlahkan 320 sampai 380 MB, di atas angka 300 MB.
- **Kejadian tak terjelaskan:** satu jalan gate11 jendelanya tertutup, dan satu jalan gate9 gagal membuka jendela. Keduanya lulus saat diulang.
- **Waktu buka:** median 1,5 detik; satu dari sepuluh jalan terakhir 5,5 detik.
- Tidak ada updater di 1.0. Versi masih `0.1.1-dev`.
- Riwayat git publik memuat artefak build lama; pencarian rahasia tidak menemukan apa pun.

Diperbaiki di fase ini: nama anggota, catatan PDF, dan ingatan Hana bisa hilang bila aplikasi mati saat sedang diketik; sisa qadha dan poin bintang yang ditukar selalu dihitung 0; kolom bersyarat `show_if` kini disembunyikan saat tidak berlaku; Hari Ini menampilkan tiga pilihan awal puasa (maju, sesuai, mundur).

Tabel lengkap F-01–F-13, K-01–K-22, dan ukuran mutu: `docs/TABEL-PERSYARATAN.md`.

## 6. Keputusan tanpa bertanya

Rinciannya di `docs/KEPUTUSAN.md`. Yang paling berpengaruh:

- Updater otomatis dimatikan; alamat contohnya dibuang.
- Menu kerangka yang tidak berfungsi disembunyikan (ruang kerja, notifikasi, paket Pro, jadwal, impor data).
- Nama anggota, catatan PDF, dan ingatan Hana kini disimpan saat diketik.
- Installer dipasang per pengguna; copot pemasangan tidak menghapus data kecuali dicentang.

## 7. Tindakan Anda

| Batas | Tindakan |
|---|---|
| Minggu ini | OA-2: cari peninjau, kirim `tinjauan-ustadz.md` (34 isi). OA-9: salin folder kunci `.cabook-keys` ke luar PC ini |
| Sebelum uji keluarga, 18–22 Januari 2027 (OA-8) | OA-4: deploy GCC (staging, uji beli, produksi) dan berikan kunci publik produksi. OA-5: daftarkan 5 SKU |
| Sebelum menjual (awal Ramadan sekitar 8 Februari 2027) | OA-6: sertifikat penandatanganan atau jalur Store. OA-10: syarat, pengembalian dana, privasi. Tentukan nomor versi |
| Kapan saja | OA-1: repo privat `cabook-editions`. OA-3: aset Hana. OA-7: rilis CACalm dengan `cacalm://` |
