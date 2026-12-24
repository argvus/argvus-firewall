---
title: Firewall
description: Periksa dan kendalikan layanan firewall ARGVUS.
---

ARGVUS Firewall menentukan koneksi dari komputer lain yang boleh mencapai komputer ini. Jendela, antarmuka terminal, dan baris perintah memakai aturan yang sama.

## Membukanya

Buka **ARGVUS Firewall** dari menu aplikasi, jalankan `argvus firewall`, atau gunakan di Control Center Administrasi Sistem > Firewall > Buka ARGVUS Firewall. Tanpa opsi, antarmuka yang dipilih di Control Center > Tampilan > Gaya Aplikasi > Antarmuka Aplikasi > ARGVUS Firewall akan terbuka; defaultnya adalah jendela. Gunakan `--gui` atau `--tui` untuk memaksa salah satunya. Tanpa layar, antarmuka terminal selalu terbuka.

## Halaman

- **Ringkasan**: sakelar **Firewall**, **Mulai bersama sistem**, **Profil perlindungan**, dan **Koneksi masuk lainnya** (Blokir atau Izinkan), yang berlaku saat tidak ada aturan yang cocok.
- **Aturan**: aturan Anda, dibaca dari atas ke bawah. Aturan pertama yang cocok yang menentukan.
- **Mendengarkan**: program yang menunggu koneksi dan siapa yang dapat menjangkaunya.
- **Diblokir**: koneksi yang ditolak dalam 24 jam terakhir. Perlu **Catat koneksi yang diblokir** di halaman Lanjutan dan membaca jurnal sistem, sehingga pengguna Anda harus diizinkan membaca jurnal sistem (secara bawaan, grup `wheel`, `adm` atau `systemd-journal`).
- **Lanjutan**: **Backend**, opsi perlindungan, **Bagikan koneksi Internet**, **Antarmuka pilihan**, serta ekspor dan impor konfigurasi.

Profil **Rumah**, **Jaringan publik**, dan **Khusus** hanya mengisi opsi di halaman Lanjutan; profil tidak disimpan.

Pintasan: di jendela, Ctrl+1 sampai Ctrl+5 berpindah halaman, Ctrl+N membuat aturan, Ctrl+F mencari, Ctrl+S menerapkan, dan F5 membuang. Di terminal, tombol 1 sampai 5 berpindah halaman, `n` membuat aturan, `/` mencari, `a` menerapkan, `u` membuang, dan `?` menampilkan bantuan.

## Membuat aturan

Untuk mengizinkan port 8080 hanya untuk jaringan lokal:

1. Buka **Aturan** dan pilih **Aturan baru**.
2. Atur **Tindakan** ke **Izinkan**.
3. Atur **Protokol** ke TCP.
4. Masukkan `8080` di **Port**.
5. Di bawah **Siapa yang dapat mengakses?**, pilih **Jaringan lokal**.
6. Pilih **Simpan aturan**, lalu terapkan perubahan.

**Nama** bersifat opsional; jika kosong, port dipakai sebagai nama. **Antarmuka** bersifat opsional, misalnya `eno1`, `wlan0`, atau `virbr*`. Preset layanan seperti SSH atau Samba mengisi port untuk Anda. Port menerima nilai tunggal dan rentang, seperti `80, 443, 5000-5010`. Di **Siapa yang dapat mengakses?** tersedia Siapa saja, Jaringan lokal, Siapa saja (IPv4), dan Hanya alamat ini, seperti `192.168.0.0/24, 10.0.0.5`. Aturan berlaku untuk IPv4 dan IPv6, kecuali Siapa saja (IPv4) yang hanya mencakup IPv4.

## Contoh: izinkan SSH hanya untuk jaringan lokal

1. Buka **Aturan** dan pilih **Aturan baru** (`Ctrl+N` di jendela, `n` di terminal).
2. Pilih layanan siap pakai **SSH**, yang mengisi TCP dan port 22.
3. Di **Tindakan**, biarkan **Izinkan**.
4. Di **Siapa yang dapat mengakses?**, pilih **Jaringan lokal**.
5. Pilih **Simpan aturan**, lalu terapkan perubahan (`Ctrl+S` di jendela, `a` di terminal).
6. Dari komputer lain di jaringan lokal, jalankan `ssh pengguna@IP-komputer-ini`. Jika koneksi berhasil, pilih **Pertahankan** dalam 30 detik.

Jika SSH memakai port lain, misalnya 2222, pilih **Khusus** sebagai ganti layanan, dengan **Protokol** TCP dan **Port** `2222`, lalu uji dengan `ssh -p 2222`.

Untuk hanya menerima satu jaringan, pilih **Hanya alamat ini** dan isi `192.168.0.0/24` di **Alamat**.

## Menerapkan perubahan dengan aman

Perubahan tetap berada di draf sampai Anda menerapkannya. Saat firewall aktif, aturan baru langsung berlaku dan Anda punya 30 detik untuk mempertahankannya. Tanpa jawaban, atau jika program ditutup, aturan sebelumnya kembali dan berkas konfigurasi tidak berubah. Berkas hanya disimpan setelah Anda mengonfirmasi. Perubahan yang hanya mengganti nama aturan atau menonaktifkannya tidak meminta konfirmasi. Saat firewall mati, menerapkan hanya menyimpan berkas.

## Memilih backend

Di **Lanjutan**, **Backend** memilih program yang memuat aturan:

- **nftables** (disarankan) menyimpannya dalam tabel sendiri, `inet argvus_firewall`.
- **iptables**, untuk kompatibilitas, menyimpannya dalam rantai bernama `ARGVUS-*`.

Saat berpindah, aturan dipindahkan ke backend lainnya. Aturan program lain, seperti Docker, libvirt, atau VPN, tidak diubah. Gunakan hanya satu firewall: jika ufw atau firewalld aktif, ARGVUS menampilkan peringatan konflik.

## Perintah

- `argvus firewall` membuka antarmuka pilihan.
- `argvus firewall on [--yes]` menghidupkan firewall. Tanpa `--yes`, perintah ini meminta Anda mempertahankan aturan.
- `argvus firewall off` mematikannya.
- `argvus firewall status [--json]` menampilkan status, backend, dan peringatan.
- `argvus firewall rules` mencantumkan aturan sesuai urutan pembacaannya.
- `argvus firewall apply BERKAS [--yes]` memuat berkas konfigurasi dan meminta Anda mempertahankannya.
- `argvus firewall export` mencetak konfigurasi.

Saat diminta di terminal, jawab `y` atau `yes` dalam 30 detik. Tanpa terminal dan tanpa `--yes`, aturan baru dikembalikan. Perubahan meminta kata sandi Anda lewat polkit; membaca status tidak memintanya, dalam sesi lokal yang aktif.

## Konfigurasi dan berkas

- `/etc/argvus/firewall/firewall.toml` adalah konfigurasi yang tersimpan dan satu-satunya sumber aturan. Ubah lewat aplikasi, atau ekspor salinan, ubah, lalu muat dengan `argvus firewall apply BERKAS`.
- `argvus-firewall.service` memuat aturan tersimpan saat boot, sebelum jaringan aktif. Hanya helper-nya, `/usr/lib/argvus-firewall/helper`, yang berjalan sebagai root, lewat polkit.
- `/var/lib/argvus-firewall/migration.json` menyimpan laporan impor sampai laporan itu dibuang.

## Peningkatan dari versi sebelumnya

Versi sebelumnya (0.0.0) memakai `config.conf` dan `rules.fw`. Pada start atau simpan pertama dengan versi ini, saat `firewall.toml` belum ada, ARGVUS mengimpor `config.conf` dan baris `iptables ... INPUT ... ACCEPT` serta `DROP` yang dikenali dari `rules.fw`.

- Baris yang tidak dikenali dicantumkan dalam laporan impor dan tidak lagi dijalankan. Buat aturan setara jika Anda membutuhkannya.
- Berkas asli tidak diubah atau dihapus.
- Apa pun yang dulu diizinkan untuk semua orang menjadi aturan untuk alamat IPv4 mana pun.
- Port 80 dan 443, yang dibiarkan terbuka oleh versi lama tanpa ditampilkan, menjadi aturan yang terlihat. Hapus aturan itu jika komputer ini bukan server web.
- Aturan yang ditinggalkan versi lama diganti saat Anda menghidupkan firewall.

## Pemecahan masalah

- **Terkunci setelah menerapkan.** Jangan pertahankan aturan yang memblokir Anda: setelah 30 detik aturan sebelumnya kembali. Jika sudah dipertahankan dan akses hilang, masuk secara lokal lalu jalankan `argvus firewall off`, atau gunakan sakelar **Firewall**.
- **Status "Berubah".** Program lain mengubah aturan. Matikan lalu hidupkan lagi firewall untuk memulihkannya.
- **Konflik.** Firewall lain sedang aktif. Nonaktifkan ufw atau firewalld agar hanya satu yang tersisa.
- **Docker.** Port yang dipublikasikan Docker tidak melewati aturan ini. Peringatan muncul selama antarmuka `docker0` ada. Batasi port tersebut di pengaturan Docker.
- **Halaman Diblokir kosong atau galat akses.** Aktifkan **Catat koneksi yang diblokir**, izinkan pengguna Anda membaca jurnal sistem (secara bawaan, grup `wheel`, `adm` atau `systemd-journal`), lalu masuk lagi.
- **Semua diblokir.** Konfigurasi tersimpan tidak dapat dibaca, sehingga aturan bawaan digunakan. Peringatan menyebutkan alasannya; perbaiki atau simpan ulang berkas.
