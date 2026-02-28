use grammers_client::{Client, SenderPool};
use grammers_session::storages::SqliteSession;
use std::error::Error;
use std::io::{self, Write};
use std::sync::Arc;
use dotenv::dotenv;
use std::env;


#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>>{
    dotenv().ok();

    let api_id: i32 = env::var("TELEGRAM_API_ID").expect("telegram api_id not set in .env")
        .parse()
        .expect("telegram api_id must be number");

    let api_hash: &str = &env::var("TELEGRAM_API_HASH").expect("telegram api_hash not set in .env");

    println!("connecting to telegram");

    let session = Arc::new(SqliteSession::open("telegram_session.db").await?);
    let pool = SenderPool::new(session, api_id);
    let handle = pool.handle;
    let client = Client::new(handle); 
    let runner = pool.runner; 
    let network_handle = tokio::spawn(async move {
        runner.run().await; Ok::<(), std::io::Error>(())

    });

    if !client.is_authorized().await?{
        print!("enter phone number: ");
        io::stdout().flush()?;
        let mut phone_number = String::new();
        io::stdin().read_line(&mut phone_number)?;
        let phone_number = phone_number.trim();

        let token = client.request_login_code(&phone_number, api_hash).await?;

        print!("enter code: ");

        io::stdout().flush()?;
        let mut code = String::new();
        io::stdin().read_line(&mut code)?;
        let code = code.trim();


        match client.sign_in(&token, code).await {
            Ok(_) => println!("login successful"),
            Err(grammers_client::SignInError::PasswordRequired(token)) => {
                println!("2FA required");
                print!("enter password");
                io::stdout().flush()?;
                let mut password = String::new();
                io::stdin().read_line(&mut password)?;
                let password = password.trim();

                client.check_password(token, password).await?;
                println!("login successful 2FA");

            }
            Err(e) => return Err(e.into()),
        }
    }

    let mut dialogs = client.iter_dialogs();
    if let Some(dialog) = dialogs.next().await?{
        let peer  = dialog.peer();
        println!("connected, latest chat: {}", peer.name().unwrap_or("unknown"));
        let mut messages = client.iter_messages(dialog.peer_ref());

        if let Some(last_msg) = messages.next().await?{
            println!("last message text: {}", last_msg.text());
        }
    }

    client.disconnect();
    let _ = network_handle.await;
    Ok(())
}
