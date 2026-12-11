use std::collections::VecDeque;
use std::env;
use std::fs;
use std::io::{self, BufRead, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread;

struct Config {
    urls: Vec<String>,
    output_dir: PathBuf,
    jobs: usize,
    quality: String,
}

fn print_help() {
    println!(
        "yt-mp3 - Hızlı toplu YouTube MP3 indirici (yt-dlp + ffmpeg)\n\n\
         KULLANIM:\n\
           yt-mp3 [SEÇENEKLER] [URL...]\n\n\
         SEÇENEKLER:\n\
           -f, --file <DOSYA>    Linkleri dosyadan oku (her satırda 1 link, # yorum)\n\
           -o, --output <KLASÖR> Çıktı klasörü (varsayılan: ./downloads)\n\
           -j, --jobs <SAYI>     Eşzamanlı indirme sayısı (varsayılan: 3)\n\
           -q, --quality <DEĞER> Ses kalitesi: 0 (en iyi) veya 192K, 320K (varsayılan: 0)\n\
           -h, --help            Bu yardım mesajını göster\n\n\
         ÖRNEKLER:\n\
           yt-mp3 https://youtu.be/abc https://youtu.be/def\n\
           yt-mp3 -f links.txt -o ./muzik -j 4\n\
           yt-mp3                (interaktif mod: linkleri yapıştır, boş satırla başlat)"
    );
}

fn parse_args() -> Result<Config, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut urls = Vec::new();
    let mut output_dir = PathBuf::from("downloads");
    let mut jobs: usize = 3;
    let mut quality = String::from("0");

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "-h" | "--help" => {
                print_help();
                std::process::exit(0);
            }
            "-f" | "--file" => {
                i += 1;
                let path = args.get(i).ok_or("-f/--file için dosya yolu gerekli")?;
                let content = fs::read_to_string(path)
                    .map_err(|e| format!("Dosya okunamadı ({path}): {e}"))?;
                for line in content.lines() {
                    let trimmed = line.trim();
                    if !trimmed.is_empty() && !trimmed.starts_with('#') {
                        urls.push(trimmed.to_string());
                    }
                }
            }
            "-o" | "--output" => {
                i += 1;
                let dir = args.get(i).ok_or("-o/--output için klasör yolu gerekli")?;
                output_dir = PathBuf::from(dir);
            }
            "-j" | "--jobs" => {
                i += 1;
                let val = args.get(i).ok_or("-j/--jobs için sayı gerekli")?;
                jobs = val
                    .parse::<usize>()
                    .map_err(|_| format!("Geçersiz -j değeri: {val}"))?
                    .max(1);
            }
            "-q" | "--quality" => {
                i += 1;
                let val = args.get(i).ok_or("-q/--quality için değer gerekli")?;
                quality = val.clone();
            }
            arg if arg.starts_with('-') => {
                return Err(format!("Bilinmeyen seçenek: {arg} (yardım için -h)"));
            }
            url => {
                urls.push(url.to_string());
            }
        }
        i += 1;
    }

    Ok(Config {
        urls,
        output_dir,
        jobs,
        quality,
    })
}

fn read_urls_interactive() -> Vec<String> {
    println!("YouTube linklerini alt alta yapıştır (bitirmek için boş satırda Enter):");
    let stdin = io::stdin();
    let mut urls = Vec::new();
    for line in stdin.lock().lines() {
        match line {
            Ok(l) => {
                let trimmed = l.trim();
                if trimmed.is_empty() {
                    break;
                }
                if !trimmed.starts_with('#') {
                    urls.push(trimmed.to_string());
                }
            }
            Err(_) => break,
        }
    }
    urls
}

fn check_tool(name: &str, version_arg: &str) -> bool {
    Command::new(name)
        .arg(version_arg)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map(|s| s.success())
        .unwrap_or(false)
}

fn download_one(url: &str, output_dir: &PathBuf, quality: &str) -> Result<(), String> {
    let out_template = output_dir.join("%(title)s.%(ext)s");
    let out_str = out_template.to_string_lossy().to_string();

    let output = Command::new("yt-dlp")
        .args([
            "-f",
            "bestaudio/best",
            "-x",
            "--audio-format",
            "mp3",
            "--audio-quality",
            quality,
            "--no-warnings",
            "-o",
            &out_str,
            url,
        ])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|e| format!("yt-dlp başlatılamadı: {e}"))?;

    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let msg = stderr
            .lines()
            .last()
            .unwrap_or("Bilinmeyen hata")
            .trim()
            .to_string();
        Err(msg)
    }
}

fn main() {
    let mut cfg = match parse_args() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("Hata: {e}");
            std::process::exit(1);
        }
    };

    if !check_tool("yt-dlp", "--version") {
        eprintln!("Hata: `yt-dlp` PATH içinde bulunamadı.");
        std::process::exit(1);
    }
    if !check_tool("ffmpeg", "-version") {
        eprintln!("Hata: `ffmpeg` PATH içinde bulunamadı.");
        std::process::exit(1);
    }

    if cfg.urls.is_empty() {
        cfg.urls = read_urls_interactive();
    }

    if cfg.urls.is_empty() {
        println!("İndirilecek link yok.");
        return;
    }

    if let Err(e) = fs::create_dir_all(&cfg.output_dir) {
        eprintln!("Çıktı klasörü oluşturulamadı: {e}");
        std::process::exit(1);
    }

    let total = cfg.urls.len();
    let worker_count = cfg.jobs.min(total);
    println!(
        "{total} link indiriliyor | Klasör: {} | Paralel: {worker_count} | Kalite: {}",
        cfg.output_dir.display(),
        cfg.quality
    );

    let queue: Arc<Mutex<VecDeque<(usize, String)>>> = Arc::new(Mutex::new(
        cfg.urls
            .into_iter()
            .enumerate()
            .map(|(i, u)| (i + 1, u))
            .collect(),
    ));
    let failed: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(Vec::new()));
    let ok_count = Arc::new(Mutex::new(0usize));
    let out_dir = Arc::new(cfg.output_dir);
    let quality = Arc::new(cfg.quality);

    let mut handles = Vec::with_capacity(worker_count);
    for _ in 0..worker_count {
        let queue = Arc::clone(&queue);
        let failed = Arc::clone(&failed);
        let ok_count = Arc::clone(&ok_count);
        let out_dir = Arc::clone(&out_dir);
        let quality = Arc::clone(&quality);

        handles.push(thread::spawn(move || loop {
            let item = {
                let mut q = queue.lock().unwrap();
                q.pop_front()
            };
            let Some((idx, url)) = item else { break };

            println!("[{idx}/{total}] İndiriliyor: {url}");
            let _ = io::stdout().flush();

            match download_one(&url, &out_dir, &quality) {
                Ok(()) => {
                    println!("[{idx}/{total}] OK: {url}");
                    *ok_count.lock().unwrap() += 1;
                }
                Err(err) => {
                    eprintln!("[{idx}/{total}] HATA: {url} -> {err}");
                    failed.lock().unwrap().push((url, err));
                }
            }
        }));
    }

    for h in handles {
        let _ = h.join();
    }

    let ok = *ok_count.lock().unwrap();
    let fails = failed.lock().unwrap();
    println!("\nBitti: {ok}/{total} başarılı, {} hatalı.", fails.len());
    if !fails.is_empty() {
        println!("Hatalı linkler:");
        for (url, err) in fails.iter() {
            println!("  - {url} ({err})");
        }
    }
}
