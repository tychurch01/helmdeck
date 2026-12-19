//! Helmdeck: phone control panel for Star Citizen, via the game's telemetry service.
use helmdeck_server::config::{valid_passphrase, Config};
use helmdeck_server::link::{reprompt_on_reject, GameLink, LinkConfig};
use helmdeck_server::mock::{demo_actions, MockGame};
use helmdeck_server::pairing::Pairing;
use helmdeck_server::web::router;
use std::io::{BufRead, Write};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

const NOTICE: &str = "This project is unofficial and independent. It is neither endorsed nor supported by \
Roberts Space Industries or Cloud Imperium Games.";

const HELP: &str = "\
helmdeck [--mock] [--reset-passphrase] [--port N]

  --mock              run against a built-in fake game (no Star Citizen needed)
  --reset-passphrase  ask for the game telemetry passphrase again
  --port N            web port for phones (default 7878)
  --config PATH       settings file (default: %APPDATA%\\helmdeck\\config.toml)";

fn prompt_passphrase() -> String {
    println!();
    println!("Enter the game's telemetry passphrase.");
    println!("In Star Citizen: Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase.");
    loop {
        print!("Passphrase: ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().lock().read_line(&mut line).unwrap_or(0) == 0 {
            std::process::exit(1);
        }
        let p = line.trim().to_string();
        if valid_passphrase(&p) {
            return p;
        }
        println!("That doesn't look right (1-128 printable characters).");
    }
}

fn print_qr(url: &str) {
    if let Ok(code) = qrcode::QrCode::new(url.as_bytes()) {
        let qr = code
            .render::<qrcode::render::unicode::Dense1x2>()
            .dark_color(qrcode::render::unicode::Dense1x2::Light)
            .light_color(qrcode::render::unicode::Dense1x2::Dark)
            .build();
        println!("{qr}");
    }
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{HELP}");
        return;
    }
    let mock = args.iter().any(|a| a == "--mock");
    let reset = args.iter().any(|a| a == "--reset-passphrase");
    let port_arg = args.iter().position(|a| a == "--port").and_then(|i| args.get(i + 1)).and_then(|p| p.parse().ok());

    println!("Helmdeck {} — phone control panel for Star Citizen", env!("CARGO_PKG_VERSION"));
    println!("{NOTICE}");

    let cfg_path = args
        .iter()
        .position(|a| a == "--config")
        .and_then(|i| args.get(i + 1))
        .map(std::path::PathBuf::from)
        .unwrap_or_else(Config::default_path);
    let mut cfg = Config::load_or_default(&cfg_path);
    if let Some(p) = port_arg {
        cfg.web_port = p;
    }

    let (game_addr, passphrase, _mock_handle) = if mock {
        let (addr, handle) = MockGame::start("mock", demo_actions()).await;
        println!("Running against the built-in fake game at {addr}.");
        (addr.to_string(), "mock".to_string(), Some(handle))
    } else {
        if reset || cfg.passphrase.is_none() {
            cfg.passphrase = Some(prompt_passphrase());
            if let Err(e) = cfg.save(&cfg_path) {
                eprintln!("Could not save settings to {}: {e}", cfg_path.display());
            }
        }
        (cfg.game_addr.clone(), cfg.passphrase.clone().unwrap_or_default(), None)
    };

    let link = GameLink::spawn(LinkConfig { addr: game_addr, passphrase });
    let mut pairing = Pairing::new(cfg.tokens.clone());
    pairing.set_on_new_code(|c| println!("New pairing code for the next phone:  {c}"));
    let pairing = Arc::new(Mutex::new(pairing));
    let code = pairing.lock().unwrap().code().to_string();

    let save_cfg = Arc::new(Mutex::new((cfg.clone(), cfg_path.clone())));
    let tokens_cfg = save_cfg.clone();
    let on_new_token = Arc::new(move |tokens: Vec<String>| {
        let mut g = tokens_cfg.lock().unwrap();
        g.0.tokens = tokens;
        if let Err(e) = g.0.save(&g.1) {
            eprintln!("Could not save paired phones to {}: {e}", g.1.display());
        }
    });
    if !mock {
        // If the game rejects the passphrase (mistyped, or regenerated in game), ask here.
        let ask = || {
            println!();
            println!("The game rejected the telemetry passphrase. Paste the current one");
            println!("(Options > Comms, FOIP, VR & Head Tracking > Game Telemetry Passphrase):");
            print!("Passphrase: ");
            let _ = std::io::stdout().flush();
            let mut line = String::new();
            match std::io::stdin().lock().read_line(&mut line) {
                Ok(n) if n > 0 => Some(line),
                _ => None,
            }
        };
        let pass_cfg = save_cfg.clone();
        let save = move |p: &str| {
            let mut g = pass_cfg.lock().unwrap();
            g.0.passphrase = Some(p.to_string());
            if let Err(e) = g.0.save(&g.1) {
                eprintln!("Could not save settings to {}: {e}", g.1.display());
            }
        };
        tokio::spawn(reprompt_on_reject(link.clone(), ask, save));
    }

    let bind = SocketAddr::from(([0, 0, 0, 0], cfg.web_port));
    let listener = match tokio::net::TcpListener::bind(bind).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("Can't listen on port {}: {e}. Try --port 7879.", cfg.web_port);
            std::process::exit(1);
        }
    };
    let addrs = helmdeck_server::net::lan_addrs();
    let ip = addrs.first().map(|(_, ip)| ip.to_string()).unwrap_or_else(|| "127.0.0.1".into());
    let url = format!("http://{ip}:{}", cfg.web_port);
    println!();
    println!("On your phone (same Wi-Fi), open:  {url}");
    print_qr(&url);
    if addrs.len() > 1 {
        println!("If that doesn't load, try another address of this PC:");
        for (name, ip) in addrs.iter().skip(1) {
            println!("  http://{ip}:{}   ({name})", cfg.web_port);
        }
    }
    println!("Pairing code:  {code}");
    println!("If Windows Firewall asks, allow Helmdeck on private networks.");
    println!("Settings: {}", cfg_path.display());
    println!();

    // Log link status changes.
    let mut st = link.status();
    tokio::spawn(async move {
        loop {
            let s = *st.borrow_and_update();
            println!("Game link: {s:?}");
            if s == helmdeck_shared::protocol::LinkStatus::GameNotReachable {
                println!("  Can't reach the game at its telemetry port. Is Star Citizen running, and does user.cfg");
                println!("  in the game folder (e.g. ...\\StarCitizen\\LIVE) contain:");
                println!("    server.game.telemetry.enabled = 1");
                println!("    server.game.telemetry.trigger.actions.enabled = 1");
                println!("  Restart the game after editing user.cfg.");
            }
            if st.changed().await.is_err() {
                break;
            }
        }
    });

    let app = router(link, pairing, on_new_token);
    if let Err(e) = axum::serve(listener, app).await {
        eprintln!("Server error: {e}");
    }
}
