use crate::models::{BundleCreationResult, CatalogApp, DownloadProgressEvent};
use futures_util::StreamExt;
use reqwest::header::{ACCEPT_RANGES, CONTENT_LENGTH, RANGE};
use std::fs::{self, File, OpenOptions};
use std::io::{Seek, SeekFrom, Write};
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::sync::Semaphore;

const CREATE_NO_WINDOW: u32 = 0x08000000;

pub fn get_builtin_catalog() -> Vec<CatalogApp> {
    let items: Vec<(&str, &str, &str, &str, &str, &str, &str, &str, &str, &str, u32, bool)> = vec![
        // Browsers
        ("chrome", "Google Chrome", "Browsers", "Fast, secure web browser by Google", "Google", "Latest", "Google.Chrome", "https://dl.google.com/chrome/install/latest/chrome_installer.exe", "/silent /install", "exe", 95, true),
        ("firefox", "Mozilla Firefox", "Browsers", "Open-source privacy-focused browser", "Mozilla", "Latest", "Mozilla.Firefox", "https://download.mozilla.org/?product=firefox-latest-ssl&os=win64&lang=en-US", "-ms", "exe", 62, true),
        ("brave", "Brave Browser", "Browsers", "Ad-blocking privacy browser based on Chromium", "Brave Software", "Latest", "Brave.Brave", "https://laptop-updates.brave.com/latest/winx64", "--silent --install", "exe", 110, true),
        ("edge", "Microsoft Edge", "Browsers", "Microsoft Chromium web browser", "Microsoft", "Latest", "Microsoft.Edge", "", "/silent /install", "exe", 140, false),
        ("vivaldi", "Vivaldi", "Browsers", "Highly customizable power-user browser", "Vivaldi", "Latest", "Vivaldi.Vivaldi", "", "--vivaldi-silent", "exe", 105, false),
        ("zen", "Zen Browser", "Browsers", "Beautifully designed privacy-first Firefox fork", "Zen Team", "Latest", "Zen-Team.Zen-Browser", "", "/S", "exe", 75, false),

        // Developer Tools
        ("vscode", "Visual Studio Code", "Developer Tools", "Lightweight extensible code editor by Microsoft", "Microsoft", "Latest", "Microsoft.VisualStudioCode", "https://code.visualstudio.com/sha/download?build=stable&os=win32-x64-user", "/VERYSILENT /NORESTART /MERGETASKS=!runcode,addcontextmenufiles,addcontextmenufolders,addtopath", "exe", 98, true),
        ("git", "Git for Windows", "Developer Tools", "Distributed version control system + Git Bash", "Git", "Latest", "Git.Git", "", "/VERYSILENT /NORESTART", "exe", 65, true),
        ("nodejs", "Node.js LTS", "Developer Tools", "JavaScript runtime built on Chrome V8", "OpenJS Foundation", "LTS", "OpenJS.NodeJS.LTS", "", "/qn /norestart", "msi", 32, true),
        ("python", "Python 3.12", "Developer Tools", "Python programming language & pip", "Python Software Foundation", "3.12", "Python.Python.3.12", "", "/quiet InstallAllUsers=1 PrependPath=1", "exe", 26, true),
        ("rustup", "Rust (rustup)", "Developer Tools", "Rust toolchain installer", "Rust Foundation", "Latest", "Rustlang.Rustup", "https://static.rust-lang.org/rustup/dist/x86_64-pc-windows-msvc/rustup-init.exe", "-y", "exe", 14, false),
        ("docker", "Docker Desktop", "Developer Tools", "Containerization platform for Windows", "Docker Inc.", "Latest", "Docker.DockerDesktop", "https://desktop.docker.com/win/main/amd64/Docker%20Desktop%20Installer.exe", "install --quiet", "exe", 580, false),
        ("windowsterminal", "Windows Terminal", "Developer Tools", "Modern tabbed terminal for PowerShell, WSL & CMD", "Microsoft", "Latest", "Microsoft.WindowsTerminal", "", "", "exe", 25, true),
        ("notepadpp", "Notepad++", "Developer Tools", "Fast, lightweight source code & text editor", "Don Ho", "Latest", "Notepad++.Notepad++", "", "/S", "exe", 5, true),
        ("postman", "Postman", "Developer Tools", "API development and testing platform", "Postman", "Latest", "Postman.Postman", "https://dl.pstmn.io/download/latest/win64", "-s", "exe", 160, false),
        ("dbeaver", "DBeaver Community", "Developer Tools", "Universal database manager & SQL client", "DBeaver", "Latest", "dbeaver.dbeaver", "https://dbeaver.io/files/dbeaver-ce-latest-x86_64-setup.exe", "/S", "exe", 120, false),
        ("githubdesktop", "GitHub Desktop", "Developer Tools", "Visual Git client for GitHub workflows", "GitHub", "Latest", "GitHub.GitHubDesktop", "https://central.github.com/deployments/desktop/desktop/latest/win32", "-s", "exe", 135, false),

        // Runtimes & SDKs
        ("vcredist", "VC++ Redistributable 2015-2022 (x64)", "Runtimes & SDKs", "Required runtime libraries for C++ apps & games", "Microsoft", "2022", "Microsoft.VCRedist.2015+.x64", "https://aka.ms/vs/17/release/vc_redist.x64.exe", "/install /quiet /norestart", "exe", 24, true),
        ("vcredist86", "VC++ Redistributable 2015-2022 (x86)", "Runtimes & SDKs", "32-bit C++ runtime libraries", "Microsoft", "2022", "Microsoft.VCRedist.2015+.x86", "https://aka.ms/vs/17/release/vc_redist.x86.exe", "/install /quiet /norestart", "exe", 13, false),
        ("dotnet8", ".NET Desktop Runtime 8", "Runtimes & SDKs", "Required for modern .NET desktop apps", "Microsoft", "8.0", "Microsoft.DotNet.DesktopRuntime.8", "", "/install /quiet /norestart", "exe", 55, true),
        ("java21", "Eclipse Temurin JDK 21", "Runtimes & SDKs", "Open-source Java 21 LTS runtime & JDK", "Eclipse Adoptium", "21", "EclipseAdoptium.Temurin.21.JDK", "", "/qn", "msi", 180, false),
        ("directx", "DirectX End-User Runtime", "Runtimes & SDKs", "Legacy DirectX 9/10/11 components for games", "Microsoft", "9.29", "Microsoft.DirectX", "", "/Q", "exe", 96, false),

        // Utilities & System
        ("powertoys", "Microsoft PowerToys", "Utilities & System", "Essential Windows power-user utilities suite", "Microsoft", "Latest", "Microsoft.PowerToys", "", "/quiet /norestart", "exe", 240, true),
        ("everything", "Everything Search", "Utilities & System", "Instant filename search for NTFS drives", "voidtools", "1.4", "voidtools.Everything", "https://www.voidtools.com/Everything-1.4.1.1026.x64-Setup.exe", "/S", "exe", 2, true),
        ("wiztree", "WizTree", "Utilities & System", "Ultra-fast disk space analyzer", "Antibody Software", "Latest", "AntibodySoftware.WizTree", "", "/VERYSILENT /NORESTART", "exe", 6, true),
        ("rufus", "Rufus", "Utilities & System", "Create bootable USB drives quickly", "Pete Batard", "Latest", "Rufus.Rufus", "", "", "exe", 2, false),
        ("cpuz", "CPU-Z", "Utilities & System", "Detailed CPU, RAM & motherboard diagnostics", "CPUID", "Latest", "CPUID.CPU-Z", "", "/VERYSILENT /NORESTART", "exe", 4, false),
        ("hwinfo", "HWiNFO", "Utilities & System", "Comprehensive hardware monitoring & sensors", "REALiX", "Latest", "REALiX.HWiNFO", "", "/VERYSILENT /NORESTART", "exe", 15, false),
        ("sharex", "ShareX", "Utilities & System", "Screen capture, recording & productivity tool", "ShareX Team", "Latest", "ShareX.ShareX", "", "/VERYSILENT /NORESTART", "exe", 18, true),
        ("bleachbit", "BleachBit", "Utilities & System", "System cleaner for cache, logs & temp files", "BleachBit", "Latest", "BleachBit.BleachBit", "", "/S", "exe", 14, false),

        // Compression & File
        ("7zip", "7-Zip", "Compression & File", "High-compression open-source file archiver", "Igor Pavlov", "Latest", "7zip.7zip", "https://www.7-zip.org/a/7z2409-x64.exe", "/S", "exe", 2, true),
        ("winrar", "WinRAR", "Compression & File", "Classic RAR & ZIP archive manager", "RARLAB", "Latest", "RARLab.WinRAR", "https://www.win-rar.com/fileadmin/winrar-versions/winrar/winrar-x64-701.exe", "/S", "exe", 4, true),
        ("teracopy", "TeraCopy", "Compression & File", "Faster, verifiable file copying utility", "Code Sector", "Latest", "CodeSector.TeraCopy", "", "/quiet", "exe", 11, false),

        // Media & Graphics
        ("vlc", "VLC Media Player", "Media & Graphics", "Plays virtually every video & audio format", "VideoLAN", "Latest", "VideoLAN.VLC", "https://get.videolan.org/vlc/last/win64/vlc-3.0.21-win64.exe", "/L=1033 /S", "exe", 43, true),
        ("obs", "OBS Studio", "Media & Graphics", "Free open-source streaming & screen recording", "OBS Project", "Latest", "OBSProject.OBSStudio", "", "/S", "exe", 130, true),
        ("spotify", "Spotify", "Media & Graphics", "Music & podcast streaming desktop client", "Spotify", "Latest", "Spotify.Spotify", "https://download.scdn.co/SpotifySetup.exe", "/silent", "exe", 90, true),
        ("gimp", "GIMP", "Media & Graphics", "GNU Image Manipulation Program", "GIMP Team", "Latest", "GIMP.GIMP.2", "", "/VERYSILENT /NORESTART", "exe", 310, false),
        ("paintdotnet", "Paint.NET", "Media & Graphics", "Fast, intuitive image & photo editor", "dotPDN", "Latest", "dotPDN.PaintDotNet", "", "/auto", "exe", 75, false),
        ("handbrake", "HandBrake", "Media & Graphics", "Open-source video transcoder", "HandBrake Team", "Latest", "HandBrake.HandBrake", "", "/S", "exe", 25, false),

        // Communication
        ("discord", "Discord", "Communication", "Voice, video & text chat for communities", "Discord Inc.", "Latest", "Discord.Discord", "https://discord.com/api/downloads/distributions/app/installers/latest?channel=stable&platform=win&arch=x64", "-s", "exe", 105, true),
        ("telegram", "Telegram Desktop", "Communication", "Fast, cloud-synced messaging app", "Telegram FZ-LLC", "Latest", "Telegram.TelegramDesktop", "https://telegram.org/dl/desktop/win64", "/VERYSILENT /NORESTART", "exe", 48, true),
        ("zoom", "Zoom Workplace", "Communication", "Video conferencing & meetings", "Zoom", "Latest", "Zoom.Zoom", "https://zoom.us/client/latest/ZoomInstallerFull.msi?archType=x64", "/qn /norestart", "msi", 85, false),
        ("slack", "Slack", "Communication", "Team messaging & workspace collaboration", "Salesforce", "Latest", "SlackTechnologies.Slack", "", "-s", "exe", 130, false),

        // Gaming
        ("steam", "Steam", "Gaming", "PC gaming platform & store by Valve", "Valve", "Latest", "Valve.Steam", "https://cdn.akamai.steamstatic.com/client/installer/SteamSetup.exe", "/S", "exe", 3, true),
        ("epicgames", "Epic Games Launcher", "Gaming", "Epic Games store & Unreal Engine launcher", "Epic Games", "Latest", "EpicGames.EpicGamesLauncher", "", "/quiet /norestart", "msi", 180, false),
        ("playnite", "Playnite", "Gaming", "Open-source unified video game library manager", "Josef Nemec", "Latest", "Playnite.Playnite", "", "/VERYSILENT", "exe", 85, false),

        // Security & Cloud & Productivity
        ("bitwarden", "Bitwarden", "Security & Privacy", "Open-source cross-platform password manager", "Bitwarden", "Latest", "Bitwarden.Bitwarden", "https://vault.bitwarden.com/download/?app=desktop&platform=windows", "/S", "exe", 95, true),
        ("protonvpn", "Proton VPN", "Security & Privacy", "High-speed Swiss privacy VPN", "Proton AG", "Latest", "Proton.ProtonVPN", "", "/silent", "exe", 75, false),
        ("obsidian", "Obsidian", "Productivity", "Markdown knowledge base & note-taking app", "Obsidian", "Latest", "Obsidian.Obsidian", "", "/S", "exe", 130, true),
        ("notion", "Notion", "Productivity", "All-in-one workspace for notes, docs & tasks", "Notion Labs", "Latest", "Notion.Notion", "", "/S", "exe", 145, false),
        ("libreoffice", "LibreOffice", "Productivity", "Free open-source office suite", "The Document Foundation", "Latest", "TheDocumentFoundation.LibreOffice", "", "/qn /norestart", "msi", 340, false),
    ];

    items
        .into_iter()
        .map(
            |(id, name, category, description, publisher, version, winget_id, download_url, silent_args, installer_type, estimated_size_mb, popular)| CatalogApp {
                id: id.to_string(),
                name: name.to_string(),
                category: category.to_string(),
                description: description.to_string(),
                publisher: publisher.to_string(),
                version: version.to_string(),
                winget_id: winget_id.to_string(),
                download_url: download_url.to_string(),
                silent_args: silent_args.to_string(),
                installer_type: installer_type.to_string(),
                estimated_size_mb,
                popular,
            },
        )
        .collect()
}

pub fn search_winget_catalog(query: &str) -> Result<Vec<CatalogApp>, String> {
    let q = query.trim();
    if q.is_empty() {
        return Ok(Vec::new());
    }
    let output = Command::new("winget")
        .args(["search", q, "--count", "25", "--accept-source-agreements"])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .map_err(|e| format!("winget search failed: {}", e))?;

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut results = Vec::new();
    let mut header_found = false;
    let mut col_id = 0usize;
    let mut col_ver = 0usize;
    let mut col_source = 0usize;

    for line in stdout.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if !header_found {
            if line.contains("Id") && line.contains("Version") {
                col_id = line.find("Id").unwrap_or(0);
                col_ver = line.find("Version").unwrap_or(0);
                col_source = line.find("Source").unwrap_or(line.len());
                header_found = true;
            }
            continue;
        }
        if trimmed.starts_with("---") {
            continue;
        }
        if line.len() <= col_ver {
            continue;
        }

        let chars: Vec<char> = line.chars().collect();
        let slice = |s: usize, e: usize| -> String {
            if s >= chars.len() {
                return String::new();
            }
            chars[s..e.min(chars.len())]
                .iter()
                .collect::<String>()
                .trim()
                .to_string()
        };

        let name = slice(0, col_id);
        let winget_id = slice(col_id, col_ver);
        let version = slice(col_ver, col_source);
        if winget_id.is_empty() || name.is_empty() {
            continue;
        }

        results.push(CatalogApp {
            id: format!("wg_{}", winget_id.to_lowercase().replace('.', "_")),
            name,
            category: "Winget Repository".to_string(),
            description: format!("Package from Windows Package Manager ({})", winget_id),
            publisher: winget_id.split('.').next().unwrap_or("Community").to_string(),
            version,
            winget_id,
            download_url: String::new(),
            silent_args: String::new(),
            installer_type: "exe".to_string(),
            estimated_size_mb: 0,
            popular: false,
        });
    }

    Ok(results)
}

fn sanitize_filename(name: &str) -> String {
    name.chars()
        .map(|c| {
            if c.is_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect()
}

/// Multi-connection accelerated HTTP downloader (up to 8 parallel range chunks per file)
async fn download_single_app_fast(
    client: &reqwest::Client,
    app: &CatalogApp,
    dest_dir: &Path,
    handle: &AppHandle,
) -> Result<PathBuf, String> {
    let ext = if app.installer_type.is_empty() {
        "exe"
    } else {
        &app.installer_type
    };
    let file_name = format!("{}.{}", sanitize_filename(&app.id), ext);
    let dest_path = dest_dir.join(&file_name);

    // If no direct URL, try `winget download`
    if app.download_url.trim().is_empty() {
        let _ = handle.emit(
            "download-progress",
            DownloadProgressEvent {
                app_id: app.id.clone(),
                app_name: app.name.clone(),
                downloaded_bytes: 0,
                total_bytes: 0,
                speed_bytes_per_sec: 0,
                status: "downloading".to_string(),
                file_path: None,
                error: None,
            },
        );

        let wg_dir = dest_dir.join(sanitize_filename(&app.id));
        fs::create_dir_all(&wg_dir).map_err(|e| e.to_string())?;
        let out = Command::new("winget")
            .args([
                "download",
                "--id",
                &app.winget_id,
                "-e",
                "-d",
                &wg_dir.to_string_lossy(),
                "--accept-package-agreements",
                "--accept-source-agreements",
            ])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .map_err(|e| format!("winget download failed for {}: {}", app.name, e))?;

        if !out.status.success() {
            let err = format!(
                "winget download failed for {}: {}",
                app.name,
                String::from_utf8_lossy(&out.stderr)
            );
            let _ = handle.emit(
                "download-progress",
                DownloadProgressEvent {
                    app_id: app.id.clone(),
                    app_name: app.name.clone(),
                    downloaded_bytes: 0,
                    total_bytes: 0,
                    speed_bytes_per_sec: 0,
                    status: "failed".to_string(),
                    file_path: None,
                    error: Some(err.clone()),
                },
            );
            return Err(err);
        }

        // Find downloaded installer inside wg_dir
        let found = fs::read_dir(&wg_dir)
            .ok()
            .and_then(|rd| {
                rd.filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .find(|p| {
                        p.is_file()
                            && matches!(
                                p.extension().and_then(|s| s.to_str()).map(|s| s.to_lowercase()).as_deref(),
                                Some("exe") | Some("msi") | Some("msix") | Some("zip")
                            )
                    })
            })
            .ok_or_else(|| format!("No installer found after winget download for {}", app.name))?;

        let sz = fs::metadata(&found).map(|m| m.len()).unwrap_or(0);
        let _ = handle.emit(
            "download-progress",
            DownloadProgressEvent {
                app_id: app.id.clone(),
                app_name: app.name.clone(),
                downloaded_bytes: sz,
                total_bytes: sz,
                speed_bytes_per_sec: 0,
                status: "completed".to_string(),
                file_path: Some(found.to_string_lossy().to_string()),
                error: None,
            },
        );
        return Ok(found);
    }

    // Probe HEAD for Content-Length and Accept-Ranges
    let head_res = client.head(&app.download_url).send().await;
    let (total_bytes, supports_ranges) = match head_res {
        Ok(resp) => {
            let len = resp
                .headers()
                .get(CONTENT_LENGTH)
                .and_then(|v| v.to_str().ok())
                .and_then(|s| s.parse::<u64>().ok())
                .unwrap_or(0);
            let ranges = resp
                .headers()
                .get(ACCEPT_RANGES)
                .and_then(|v| v.to_str().ok())
                .map(|s| s.eq_ignore_ascii_case("bytes"))
                .unwrap_or(false);
            (len, ranges)
        }
        Err(_) => (0, false),
    };

    let start_time = Instant::now();

    // Use 8 parallel connections if server supports byte ranges and file >= 2 MB
    if supports_ranges && total_bytes >= 2 * 1024 * 1024 {
        let file = File::create(&dest_path).map_err(|e| e.to_string())?;
        file.set_len(total_bytes).map_err(|e| e.to_string())?;
        drop(file);

        let num_chunks = 8u64;
        let chunk_size = total_bytes / num_chunks;
        let downloaded = Arc::new(AtomicU64::new(0));
        let mut tasks = Vec::new();

        // Progress reporter task
        let dl_clone = downloaded.clone();
        let handle_clone = handle.clone();
        let app_id = app.id.clone();
        let app_name = app.name.clone();
        let reporter = tokio::spawn(async move {
            loop {
                tokio::time::sleep(Duration::from_millis(200)).await;
                let done = dl_clone.load(Ordering::Relaxed);
                let elapsed = start_time.elapsed().as_secs_f64().max(0.05);
                let speed = (done as f64 / elapsed) as u64;
                let _ = handle_clone.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        app_id: app_id.clone(),
                        app_name: app_name.clone(),
                        downloaded_bytes: done,
                        total_bytes,
                        speed_bytes_per_sec: speed,
                        status: "downloading".to_string(),
                        file_path: None,
                        error: None,
                    },
                );
                if done >= total_bytes {
                    break;
                }
            }
        });

        for i in 0..num_chunks {
            let start = i * chunk_size;
            let end = if i == num_chunks - 1 {
                total_bytes - 1
            } else {
                (i + 1) * chunk_size - 1
            };
            let client = client.clone();
            let url = app.download_url.clone();
            let path = dest_path.clone();
            let dl_counter = downloaded.clone();

            tasks.push(tokio::spawn(async move {
                let range_header = format!("bytes={}-{}", start, end);
                let resp = client
                    .get(&url)
                    .header(RANGE, range_header)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;

                if !resp.status().is_success() {
                    return Err(format!("HTTP {}", resp.status()));
                }

                let mut stream = resp.bytes_stream();
                let mut f = OpenOptions::new()
                    .write(true)
                    .open(&path)
                    .map_err(|e| e.to_string())?;
                f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;

                while let Some(chunk_res) = stream.next().await {
                    let bytes = chunk_res.map_err(|e| e.to_string())?;
                    f.write_all(&bytes).map_err(|e| e.to_string())?;
                    dl_counter.fetch_add(bytes.len() as u64, Ordering::Relaxed);
                }
                Ok::<(), String>(())
            }));
        }

        for t in tasks {
            t.await.map_err(|e| e.to_string())??;
        }
        reporter.abort();
    } else {
        // Single-stream fast download
        let resp = client
            .get(&app.download_url)
            .send()
            .await
            .map_err(|e| format!("Request failed for {}: {}", app.name, e))?;

        if !resp.status().is_success() {
            return Err(format!("HTTP {} for {}", resp.status(), app.name));
        }

        let stream_total = resp.content_length().unwrap_or(total_bytes);
        let mut stream = resp.bytes_stream();
        let mut file = File::create(&dest_path).map_err(|e| e.to_string())?;
        let mut downloaded_so_far: u64 = 0;
        let mut last_emit = Instant::now();

        while let Some(chunk_res) = stream.next().await {
            let chunk = chunk_res.map_err(|e| e.to_string())?;
            file.write_all(&chunk).map_err(|e| e.to_string())?;
            downloaded_so_far += chunk.len() as u64;

            if last_emit.elapsed() >= Duration::from_millis(200) {
                let elapsed = start_time.elapsed().as_secs_f64().max(0.05);
                let speed = (downloaded_so_far as f64 / elapsed) as u64;
                let _ = handle.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        app_id: app.id.clone(),
                        app_name: app.name.clone(),
                        downloaded_bytes: downloaded_so_far,
                        total_bytes: stream_total,
                        speed_bytes_per_sec: speed,
                        status: "downloading".to_string(),
                        file_path: None,
                        error: None,
                    },
                );
                last_emit = Instant::now();
            }
        }
    }

    let final_size = fs::metadata(&dest_path).map(|m| m.len()).unwrap_or(0);
    let elapsed = start_time.elapsed().as_secs_f64().max(0.05);
    let speed = (final_size as f64 / elapsed) as u64;
    let _ = handle.emit(
        "download-progress",
        DownloadProgressEvent {
            app_id: app.id.clone(),
            app_name: app.name.clone(),
            downloaded_bytes: final_size,
            total_bytes: final_size,
            speed_bytes_per_sec: speed,
            status: "completed".to_string(),
            file_path: Some(dest_path.to_string_lossy().to_string()),
            error: None,
        },
    );

    Ok(dest_path)
}

pub async fn download_apps_concurrently(
    apps: Vec<CatalogApp>,
    dest_dir: String,
    handle: AppHandle,
) -> Result<Vec<(String, Result<PathBuf, String>)>, String> {
    let dir_path = PathBuf::from(&dest_dir);
    fs::create_dir_all(&dir_path).map_err(|e| format!("Cannot create download dir: {}", e))?;

    let client = reqwest::Client::builder()
        .user_agent("AppManager-FastDownloader/1.0")
        .timeout(Duration::from_secs(300))
        .build()
        .map_err(|e| e.to_string())?;

    let sem = Arc::new(Semaphore::new(4));
    let mut handles = Vec::new();

    for app in apps {
        let permit_sem = sem.clone();
        let client_c = client.clone();
        let dir_c = dir_path.clone();
        let app_handle_c = handle.clone();

        handles.push(tokio::spawn(async move {
            let _permit = permit_sem.acquire().await.ok();
            let app_id = app.id.clone();
            let res = download_single_app_fast(&client_c, &app, &dir_c, &app_handle_c).await;
            if let Err(ref e) = res {
                let _ = app_handle_c.emit(
                    "download-progress",
                    DownloadProgressEvent {
                        app_id: app.id.clone(),
                        app_name: app.name.clone(),
                        downloaded_bytes: 0,
                        total_bytes: 0,
                        speed_bytes_per_sec: 0,
                        status: "failed".to_string(),
                        file_path: None,
                        error: Some(e.clone()),
                    },
                );
            }
            (app_id, res)
        }));
    }

    let mut results = Vec::new();
    for h in handles {
        if let Ok(r) = h.await {
            results.push(r);
        }
    }
    Ok(results)
}

pub async fn create_bundle_installer(
    apps: Vec<CatalogApp>,
    output_dir: String,
    download_offline: bool,
    handle: AppHandle,
) -> Result<BundleCreationResult, String> {
    let stamp = chrono::Local::now().format("%Y%m%d_%H%M%S");
    let bundle_root = PathBuf::from(&output_dir).join(format!("AppManager-Bundle-{}", stamp));
    let installers_dir = bundle_root.join("installers");
    fs::create_dir_all(&installers_dir).map_err(|e| e.to_string())?;

    let mut downloaded_count = 0usize;
    let mut winget_fallback_count = 0usize;
    let mut errors = Vec::new();
    let mut local_files: std::collections::HashMap<String, PathBuf> =
        std::collections::HashMap::new();

    if download_offline {
        let dl_results = download_apps_concurrently(
            apps.clone(),
            installers_dir.to_string_lossy().to_string(),
            handle,
        )
        .await?;

        for (app_id, res) in dl_results {
            match res {
                Ok(path) => {
                    downloaded_count += 1;
                    local_files.insert(app_id, path);
                }
                Err(e) => {
                    winget_fallback_count += 1;
                    errors.push(format!("{}: {} (will use winget fallback)", app_id, e));
                }
            }
        }
    } else {
        winget_fallback_count = apps.len();
    }

    // Generate PowerShell master installer script
    let mut ps1 = String::from(
        r#"#Requires -Version 5.1
<#
.SYNOPSIS
  App Manager - Multi-App Silent Bundle Installer
#>

$ErrorActionPreference = "Continue"

# Auto-elevate to Administrator if not already elevated
$currentPrincipal = New-Object Security.Principal.WindowsPrincipal([Security.Principal.WindowsIdentity]::GetCurrent())
if (-not $currentPrincipal.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
    Write-Host "Requesting Administrator privileges..." -ForegroundColor Yellow
    Start-Process powershell.exe -Verb RunAs -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`""
    exit
}

$ScriptDir = Split-Path -Parent $MyInvocation.MyCommand.Path
Write-Host "====================================================" -ForegroundColor Cyan
Write-Host "   App Manager - Multi-App Bundle Installer" -ForegroundColor Cyan
Write-Host "====================================================" -ForegroundColor Cyan
Write-Host ""

$Succeeded = 0
$Failed = 0

function Install-AppItem {
    param(
        [string]$Name,
        [string]$LocalRelPath,
        [string]$SilentArgs,
        [string]$InstallerType,
        [string]$WingetId
    )
    Write-Host "-> Installing $Name..." -ForegroundColor White

    if ($LocalRelPath -and (Test-Path (Join-Path $ScriptDir $LocalRelPath))) {
        $FullPath = Join-Path $ScriptDir $LocalRelPath
        try {
            if ($InstallerType -eq "msi" -or $FullPath.EndsWith(".msi")) {
                $args = "/i `"$FullPath`" /qn /norestart"
                $proc = Start-Process "msiexec.exe" -ArgumentList $args -Wait -PassThru
            } else {
                if ($SilentArgs) {
                    $proc = Start-Process $FullPath -ArgumentList $SilentArgs -Wait -PassThru
                } else {
                    $proc = Start-Process $FullPath -Wait -PassThru
                }
            }
            if ($proc.ExitCode -eq 0 -or $proc.ExitCode -eq 3010) {
                Write-Host "   [OK] $Name installed from local bundle." -ForegroundColor Green
                $script:Succeeded++
                return
            } else {
                Write-Host "   [WARN] Local installer exited with code $($proc.ExitCode). Trying winget..." -ForegroundColor Yellow
            }
        } catch {
            Write-Host "   [WARN] Local install error: $_" -ForegroundColor Yellow
        }
    }

    if ($WingetId) {
        Write-Host "   Installing via winget ($WingetId)..." -ForegroundColor DarkCyan
        winget install --id $WingetId -e --silent --accept-package-agreements --accept-source-agreements
        if ($LASTEXITCODE -eq 0) {
            Write-Host "   [OK] $Name installed via winget." -ForegroundColor Green
            $script:Succeeded++
            return
        }
    }

    Write-Host "   [FAIL] Could not install $Name." -ForegroundColor Red
    $script:Failed++
}

"#,
    );

    for app in &apps {
        let rel_path = local_files
            .get(&app.id)
            .and_then(|p| p.strip_prefix(&bundle_root).ok())
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();

        let safe_name = app.name.replace('"', "`\"");
        let safe_args = app.silent_args.replace('"', "`\"");
        ps1.push_str(&format!(
            "Install-AppItem -Name \"{}\" -LocalRelPath \"{}\" -SilentArgs \"{}\" -InstallerType \"{}\" -WingetId \"{}\"\n",
            safe_name, rel_path, safe_args, app.installer_type, app.winget_id
        ));
    }

    ps1.push_str(
        r#"
Write-Host ""
Write-Host "====================================================" -ForegroundColor Cyan
Write-Host "Done! Succeeded: $Succeeded | Failed: $Failed" -ForegroundColor Green
Write-Host "====================================================" -ForegroundColor Cyan
Pause
"#,
    );

    let ps1_path = bundle_root.join("Install-All.ps1");
    fs::write(&ps1_path, ps1).map_err(|e| e.to_string())?;

    let cmd_content = "@echo off\r\ntitle App Manager - Bundle Installer\r\npowershell -NoProfile -ExecutionPolicy Bypass -File \"%~dp0Install-All.ps1\"\r\n";
    let cmd_path = bundle_root.join("Install-All.cmd");
    fs::write(&cmd_path, cmd_content).map_err(|e| e.to_string())?;

    let manifest_path = bundle_root.join("bundle-manifest.json");
    let manifest_json = serde_json::to_string_pretty(&apps).map_err(|e| e.to_string())?;
    fs::write(&manifest_path, manifest_json).map_err(|e| e.to_string())?;

    Ok(BundleCreationResult {
        output_dir: bundle_root.to_string_lossy().to_string(),
        launcher_cmd_path: cmd_path.to_string_lossy().to_string(),
        launcher_ps1_path: ps1_path.to_string_lossy().to_string(),
        manifest_path: manifest_path.to_string_lossy().to_string(),
        downloaded_count,
        winget_fallback_count,
        errors,
    })
}
