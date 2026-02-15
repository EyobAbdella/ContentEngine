use reqwest::Client;
use serde_json::json;
use anyhow::Result;
use tokio::time::{sleep, Duration};


#[tokio::main]
async fn main() -> Result<()> {
    let client = Client::new();
    const DEVICE_NAME: &str = "192.168.8.105:5555";
    const APPIUM_BASE_URL: &str = "http://localhost:4723";
    
    let caps = json!({
        "capabilities": {
            "alwaysMatch": {
                "platformName": "Android",
                "appium:automationName": "UiAutomator2",
                "appium:deviceName": DEVICE_NAME,
                "appium:appPackage": "com.instagram.android",
                "appium:appActivity": ".activity.MainTabActivity",
                "appium:noReset": true,
               "appium:forceAppLaunch": true
            }
        }
    });

    // println!("{:?}", caps);
    let res = client.post(format!("{APPIUM_BASE_URL}/session"))
        .json(&caps)
        .send()
        .await?;

    let body: serde_json::Value = res.json().await?;

    let session_id = body["value"]["sessionId"].as_str().unwrap();
    sleep(Duration::from_secs(3)).await;

    
    let tap_payload = tap_action(74, 157);
    let tap_res = client.post(&format!("{APPIUM_BASE_URL}/session/{session_id}/actions"))
        .json(&tap_payload)
        .send()
        .await?;

    let tap_resp: serde_json::Value = tap_res.json().await?;
    println!("tap response: {:?}", tap_resp);


    client.delete(&format!("{APPIUM_BASE_URL}/session/{session_id}"))
        .send()
        .await?;
        println!("Session ended");

        

    Ok(())

    
}

fn tap_action(x: u32, y: u32) -> serde_json::Value {
    json!({
        "actions": [
        {
            "type": "pointer",
            "id": "finger1",
            "parameters": {"pointerType": "touch"},
            "actions": [
                {"type": "pointerMove", "duration": 0, "x": x, "y": y},
                {"type": "pointerDown", "button": 0},
                {"type": "pointerUp", "button": 0}
                ]
                    
            }
        ]
    })
}
