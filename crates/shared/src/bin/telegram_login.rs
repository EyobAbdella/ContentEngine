use dotenvy::dotenv;
use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use std::env;
use std::io::{self, Write};
use std::sync::Arc;

#[tokio::main]
async fn main() {
    if let Err(e) = run().await {
        eprintln!("\n❌ Error: {:#}", e);
        eprintln!("\nPlease fix the issue and re-run:");
        eprintln!("  cargo run -p shared --bin telegram_login");
        std::process::exit(1);
    }
}

async fn run() -> anyhow::Result<()> {
    dotenv().ok();

    let api_id: i32 = env::var("TELEGRAM_API_ID")
        .expect("TELEGRAM_API_ID not set in .env")
        .parse()?;
    let api_hash: String =
        env::var("TELEGRAM_API_HASH").expect("TELEGRAM_API_HASH not set in .env");

    println!("\n╔══════════════════════════════════════╗");
    println!("║   Telegram Account Login Manager     ║");
    println!("╚══════════════════════════════════════╝\n");

    // Show existing accounts
    let existing = shared::telegram_accounts::list_accounts().await?;
    if !existing.is_empty() {
        println!("Existing accounts:");
        for account in &existing {
            let label = account.label.as_deref().unwrap_or("(no label)");
            println!("  • {} [{}]", account.phone_number, label);
        }
        println!();
    }

    // Get phone number
    print!("Enter phone number (with country code, e.g. +1234567890): ");
    io::stdout().flush()?;
    let mut phone_number = String::new();
    io::stdin().read_line(&mut phone_number)?;
    let phone_number = phone_number.trim().to_string();

    if phone_number.is_empty() {
        anyhow::bail!("Phone number cannot be empty.");
    }

    // Get optional label
    print!("Enter a label for this account (optional, e.g. 'main', 'scraper'): ");
    io::stdout().flush()?;
    let mut label = String::new();
    io::stdin().read_line(&mut label)?;
    let label = label.trim().to_string();
    let label_opt = if label.is_empty() {
        None
    } else {
        Some(label.as_str())
    };

    // Register account and get session file path
    let session_path = shared::telegram_accounts::register_account(&phone_number, label_opt).await?;
    let session_path_str = session_path.to_string_lossy().to_string();

    println!("Session will be stored at: {}", session_path_str);

    // Open session and connect
    let session = Arc::new(SqliteSession::open(&session_path_str).await?);
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let client = Client::new(handle);
    let runner = pool.runner;

    let _network_handle = tokio::spawn(async move {
        runner.run().await;
        Ok::<(), std::io::Error>(())
    });

    if client.is_authorized().await? {
        println!("\n✅ Account {} is already logged in!", phone_number);
        client.disconnect();
        return Ok(());
    }

    // Request login code
    println!("Requesting login code for {}...", phone_number);
    let token = client
        .request_login_code(&phone_number, &api_hash)
        .await?;

    print!("Enter the code you received: ");
    io::stdout().flush()?;
    let mut code = String::new();
    io::stdin().read_line(&mut code)?;
    let code = code.trim();

    // Sign in
    match client.sign_in(&token, code).await {
        Ok(_) => {
            println!("\n✅ Login successful for {}!", phone_number);
        }
        Err(grammers_client::SignInError::PasswordRequired(pwd_token)) => {
            println!("🔒 2FA password required.");
            print!("Enter your 2FA password: ");
            io::stdout().flush()?;
            let mut password = String::new();
            io::stdin().read_line(&mut password)?;
            let password = password.trim();

            client.check_password(pwd_token, password).await?;
            println!("\n✅ Login successful (with 2FA) for {}!", phone_number);
        }
        Err(e) => {
            eprintln!("❌ Login failed: {}", e);
            eprintln!("\nPlease re-run: cargo run -p shared --bin telegram_login");
            client.disconnect();
            return Err(e.into());
        }
    }

    println!("Account registered and session saved.");
    println!("You can now use this account with automation_service, content_listener, etc.");

    client.disconnect();
    Ok(())
}
