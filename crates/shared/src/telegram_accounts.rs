use serde::{Deserialize, Serialize};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const DB_FILE: &str = "telegram_accounts.json";
const SESSIONS_DIR: &str = "sessions";

/// A registered Telegram account.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelegramAccount {
    pub id: i64,
    pub phone_number: String,
    pub label: Option<String>,
    pub session_file: String,
}

/// Internal storage format.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct AccountsDb {
    next_id: i64,
    accounts: Vec<TelegramAccount>,
}

/// Get the sessions directory path.
fn sessions_dir() -> PathBuf {
    PathBuf::from(SESSIONS_DIR)
}

/// Load the accounts database from JSON file.
fn load_db() -> anyhow::Result<AccountsDb> {
    let path = Path::new(DB_FILE);
    if !path.exists() {
        return Ok(AccountsDb {
            next_id: 1,
            accounts: Vec::new(),
        });
    }
    let content = std::fs::read_to_string(path)?;
    let db: AccountsDb = serde_json::from_str(&content)?;
    Ok(db)
}

/// Save the accounts database to JSON file.
fn save_db(db: &AccountsDb) -> anyhow::Result<()> {
    let content = serde_json::to_string_pretty(db)?;
    std::fs::write(DB_FILE, content)?;
    Ok(())
}

/// Register a new account in the database. Returns the session file path.
pub async fn register_account(phone: &str, label: Option<&str>) -> anyhow::Result<PathBuf> {
    std::fs::create_dir_all(sessions_dir())?;

    let mut db = load_db()?;
    let session_file = sessions_dir().join(format!("{}.session", phone.replace('+', "")));
    let session_file_str = session_file.to_string_lossy().to_string();

    // Check if account already exists (update it)
    if let Some(existing) = db
        .accounts
        .iter_mut()
        .find(|a| a.phone_number == phone)
    {
        existing.label = label.map(|s| s.to_string());
        existing.session_file = session_file_str;
    } else {
        let id = db.next_id;
        db.next_id += 1;
        db.accounts.push(TelegramAccount {
            id,
            phone_number: phone.to_string(),
            label: label.map(|s| s.to_string()),
            session_file: session_file_str,
        });
    }

    save_db(&db)?;
    Ok(session_file)
}

/// List all registered accounts.
pub async fn list_accounts() -> anyhow::Result<Vec<TelegramAccount>> {
    let db = load_db()?;
    Ok(db.accounts)
}

/// Get the session file path for a specific phone number.
pub async fn get_session_path(phone: &str) -> anyhow::Result<Option<PathBuf>> {
    let db = load_db()?;
    Ok(db
        .accounts
        .iter()
        .find(|a| a.phone_number == phone)
        .map(|a| PathBuf::from(&a.session_file)))
}

/// Interactive prompt: display available accounts and let the user choose one.
/// Returns the selected account.
pub async fn prompt_select_account() -> anyhow::Result<TelegramAccount> {
    let accounts = list_accounts().await?;

    if accounts.is_empty() {
        anyhow::bail!(
            "No Telegram accounts found.\n\
             Please log in first by running: cargo run -p shared --bin telegram_login"
        );
    }

    println!("\n--- Select a Telegram Account ---");
    for (i, account) in accounts.iter().enumerate() {
        let label = account.label.as_deref().unwrap_or("(no label)");
        println!("  {}. {} [{}]", i + 1, account.phone_number, label);
    }

    print!("\nEnter account number: ");
    io::stdout().flush()?;

    let mut input = String::new();
    io::stdin().read_line(&mut input)?;
    let choice: usize = input.trim().parse().unwrap_or(0);

    if choice == 0 || choice > accounts.len() {
        anyhow::bail!("Invalid selection.");
    }

    let selected = &accounts[choice - 1];

    // Verify session file exists
    if !Path::new(&selected.session_file).exists() {
        anyhow::bail!(
            "Session file '{}' not found. Please re-login:\n  cargo run -p shared --bin telegram_login",
            selected.session_file
        );
    }

    println!(
        "✅ Using account: {} [{}]",
        selected.phone_number,
        selected.label.as_deref().unwrap_or("(no label)")
    );

    Ok(selected.clone())
}
