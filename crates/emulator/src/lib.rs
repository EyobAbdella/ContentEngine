use tokio::process::Command;
use reqwest::Client;
use serde_json::json;
use anyhow::Result;
use std::path::Path;


pub struct Emulator {
    device: String,
    appium_url: String,
    session_id: Option<String>,
    client: Client,
    
}


impl Emulator {
    pub fn new(device: &str, appium_url: &str) -> Self{
        Self {
            device: device.to_string(),
            appium_url: appium_url.to_string(),
            session_id: None,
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
                    "appium:appPackage": "com.instagram.android",
                    "appium:appActivity": ".activity.MainTabActivity",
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

    pub async fn push_media_to_android(&self, local_path: &str, remote_path: &str) -> Result<()>{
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
        Ok(())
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



}









