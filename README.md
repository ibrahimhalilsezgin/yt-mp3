# yt-mp3

Hızlı, sıfır harici crate bağımlılıklı, paralel toplu YouTube MP3 indirici (Rust + `yt-dlp` + `ffmpeg`).

## Gereksinimler

- [Rust](https://rustup.rs/) (derlemek için)
- [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) (PATH içinde)
- [`ffmpeg`](https://ffmpeg.org/) (PATH içinde)

## Kurulum

```bash
cargo build --release
```

Binary: `target/release/yt-mp3` (Windows: `target\release\yt-mp3.exe`)

## Kullanım

```bash
# 1) Dosyadan toplu indirme (her satırda 1 link, # yorum satırları atlanır)
yt-mp3 -f links.txt -o ./muzik -j 4

# 2) Doğrudan birden fazla link
yt-mp3 https://youtu.be/abc https://youtu.be/def

# 3) İnteraktif mod (linkleri alt alta yapıştır, boş satırda Enter'a bas)
yt-mp3
```

## Seçenekler

| Seçenek | Açıklama | Varsayılan |
| --- | --- | --- |
| `-f, --file <DOSYA>` | Linkleri dosyadan oku | - |
| `-o, --output <KLASÖR>` | Çıktı klasörü | `./downloads` |
| `-j, --jobs <SAYI>` | Eşzamanlı indirme sayısı | `3` |
| `-q, --quality <DEĞER>` | Ses kalitesi (`0` en iyi VBR, veya `192K`, `320K`) | `0` |
| `-h, --help` | Yardım mesajını göster | - |
