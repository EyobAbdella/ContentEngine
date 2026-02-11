use reqwest::Client;
use serde_json::json;
use anyhow::Result;


#[tokio::main]
async fn main() -> Result<()> {
    let client = Client::new();
    
    let caps = json!({
        "capabilities": {
            "alwaysMatch": {
                "platformName": "Android",
                "appium:automationName": "UiAutomator2",
                "appium:deviceName": "emulator-5554",
                "appium:appPackage": "com.android.settings",
                "appium:appActivity": ".settings",
                "appium:noReset": true
            }
        }
    });

    // println!("{:?}", caps);
    let res = client.post("http://localhost:4723/session")
        .json(&caps)
        .send()
        .await?;

    let body: serde_json::Value = res.json().await?;

    let session_id = body["value"]["sessionId"].as_str().unwrap();

    let current_activity_res = client.get(&format!("http://localhost:4723/session/{}/appium/device/current_activity", session_id))
        .send()
        .await?;


    let current_activity: serde_json::Value = current_activity_res.json().await?;
    println!("current activity {}", current_activity["value"]);

    client.delete(&format!("http://localhost:4723/session/{}", session_id))
        .send()
        .await?;
        println!("Session ended");

        

    Ok(())

    
}
