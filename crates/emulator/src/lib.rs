use tokio::process::Command;
use reqwest::Client;
use serde_json::json;
use anyhow::Result;
use std::path::Path;
use tokio::time::{sleep, Duration};


pub struct Emulator {
    device: String,
    appium_url: String,
    session_id: Option<String>,
    app_package: String,
    app_activity: String,
    client: Client,
    
}


impl Emulator {
    pub fn new(device: &str, appium_url: &str, app_package: &str, app_activity: &str) -> Self{
        Self {
            device: device.to_string(),
            appium_url: appium_url.to_string(),
            session_id: None,
            app_package: app_package.to_string(),
            app_activity: app_activity.to_string(),
            client: Client::new(),
        }
    }

    
    pub async fn create_session(&mut self) -> Result<()> {

        let caps = json!({
            "capabilities": {
                "alwaysMatch": {
                    "platformName": "Android",
                    "appium:automationName": "UiAutomator2",
                    "appium:deviceName": self.device,
                    "appium:appPackage": self.app_package,
                    "appium:appActivity": self.app_activity,
                    // "appium:appPackage": "com.instagram.android",
                    // "appium:appActivity": ".activity.MainTabActivity",
                    "appium:noReset": true,
                   "appium:forceAppLaunch": true
                }
            }
        });

        let res = self.client.post(format!("{}/session", self.appium_url))
            .json(&caps)
            .send()
            .await?;
        let body: serde_json::Value = res.json().await?;

        let session_id = body["value"]["sessionId"].as_str().unwrap();

        self.session_id = Some(session_id.to_string());

        println!("session created: {session_id}");

        Ok(())

    }

    pub async fn close_session(&self) -> Result<()>{
        if let Some(session_id) = &self.session_id{
            self.client.delete(format!("{}/session/{}", self.appium_url, session_id))
                .send()
                .await?;
        }

        Ok(())
    }

    pub async fn push_media_to_android(&self, local_path: &str, remote_path: &str) -> Result<String>{
        let status = Command::new("adb")
            .args(["-s", &self.device, "push", local_path, remote_path])
            .status().await?;

        if !status.success(){

            return Err(anyhow::anyhow!("Adb push failed"));
        } 

        let file_name = Path::new(local_path)
            .file_name()
            .ok_or_else(|| anyhow::anyhow!("Invalid local path"))?
            .to_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid file name"))?;

        let remote_file_uri = format!("file://{}/{}", remote_path.trim_end_matches('/'), file_name);

        let scan_status = Command::new("adb")
            .args([
                "-s",
                &self.device,
                "shell",
                "am",
                "broadcast",
                "-a",
                "android.intent.action.MEDIA_SCANNER_SCAN_FILE",
                "-d",
                &remote_file_uri
            ]).status().await?;
        if !scan_status.success(){
           return Err(anyhow::anyhow!("Media scan broadcast failed"));
        }
        Ok(remote_file_uri)
    }



    pub async fn tap_on_screen(&self, x: u32, y: u32) -> Result<()>{
        let payload = json!({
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
        });
        
        let session_id = self.session_id.as_ref().expect("session not initialized");
        self.client.post(format!("{}/session/{}/actions", self.appium_url, session_id)).json(&payload).send().await?;
        

        println!("tap on screen -> x: {x}, y: {y}");

        Ok(())

    }

    pub async fn terminate_app(&self, app_id: &str) -> Result<()>{
        let status = Command::new("adb")
            .args(["-s", &self.device, "shell", "am", "force-stop", app_id]).status().await?;
        if status.success(){
            println!("{app_id} terminated successfully");
            Ok(())
        } else {
            Err(anyhow::anyhow!("{app_id} terminated failed"))
        }
    }

    pub async fn input_text(&self, find_by: &str, selector: &str, text: &str) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;

        let find_payload = json!({
            "using": find_by,
            "value": selector 
        });

        let res = self.client.post(format!("{}/session/{}/element", self.appium_url, session_id)).json(&find_payload).send().await?;

        let body: serde_json::Value = res.json().await?;

        let element_id = body["value"]["element-6066-11e4-a52e-4f735466cecf"].as_str().ok_or_else(|| anyhow::anyhow!("Element not found"))?;

        let type_payload = json!({
            "text": text
        });

        self.client.post(format!("{}/session/{}/element/{}/value", self.appium_url, session_id, element_id)).json(&type_payload).send().await?;

        println!("Typed text: {text}");

        Ok(())
    }

    pub async fn wait_until_text_disappears(&self, text: &str) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("Appium session not initialized"))?;
        println!("waiting for text '{text}' to disappear....");

        loop {
            let payload = json!({
                "using": "xpath",
                "value": format!("//*[contains(@text, '{}')]", text)
            });

            let res = self.client.post(format!("{}/session/{}/element", self.appium_url, session_id)).json(&payload).send().await?;
            let body: serde_json::Value = res.json().await?;

            if body.get("value").and_then(|v| v.get("error")).is_some(){
                println!("Text disappeared");
                break;
            }

            println!("Still visible..");
            sleep(Duration::from_secs(5)).await;
        }

        Ok(())
    }


    pub async fn sleep_random_secs(min_secs: u8, max_secs: u8){
        let secs = rand::random_range(min_secs..=max_secs);
        println!("sleeping for {secs} seconds");
        sleep(Duration::from_secs(secs as u64)).await;
    }

    pub async fn delete_file_from_emulator(&self, remote_path: &str) -> Result<()> {
        let status = Command::new("adb")
            .args(["-s", &self.device, "shell", "rm", "-f", remote_path])
            .status()
            .await?;
        if status.success(){
            println!("file deleted from the emulator: {remote_path}");
            Ok(())
        } else {
            Err(anyhow::anyhow!("Failed to delete file from android: {remote_path}"))
        }

    }

    pub async fn find_element(&self, using: &str, selector: &str) -> Result<String> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        let payload = json!({ "using": using, "value": selector });
        let res = self.client
            .post(format!("{}/session/{}/element", self.appium_url, session_id))
            .json(&payload)
            .send()
            .await?;
        let body: serde_json::Value = res.json().await?;
        let element_id = body["value"]["element-6066-11e4-a52e-4f735466cecf"]
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Element not found: {} = {}", using, selector))?
            .to_string();
        Ok(element_id)
    }

    pub async fn element_exists(&self, using: &str, selector: &str) -> Result<bool> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        let payload = json!({ "using": using, "value": selector });
        let res = self.client
            .post(format!("{}/session/{}/element", self.appium_url, session_id))
            .json(&payload)
            .send()
            .await?;
        let body: serde_json::Value = res.json().await?;
        Ok(body["value"]["element-6066-11e4-a52e-4f735466cecf"].is_string())
    }

    pub async fn tap_element(&self, element_id: &str) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        self.client
            .post(format!("{}/session/{}/element/{}/click", self.appium_url, session_id, element_id))
            .json(&json!({}))
            .send()
            .await?;
        Ok(())
    }

    pub async fn type_into_element(&self, element_id: &str, text: &str) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        self.client
            .post(format!("{}/session/{}/element/{}/value", self.appium_url, session_id, element_id))
            .json(&json!({ "text": text }))
            .send()
            .await?;
        Ok(())
    }

    pub async fn clear_element(&self, element_id: &str) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        self.client
            .post(format!("{}/session/{}/element/{}/clear", self.appium_url, session_id, element_id))
            .json(&json!({}))
            .send()
            .await?;
        Ok(())
    }

    // Sends Android back key via W3C actions
    pub async fn press_back(&self) -> Result<()> {
        let session_id = self.session_id.as_ref().ok_or_else(|| anyhow::anyhow!("session not initialized"))?;
        // UiAutomator2 supports pressBack via execute_script shortcut
        self.client
            .post(format!("{}/session/{}/execute/sync", self.appium_url, session_id))
            .json(&json!({ "script": "mobile: pressKey", "args": [{"keycode": 4}] }))
            .send()
            .await?;
        Ok(())
    }
}





