use reqwest::Client;
use serde_json::json;
use dotenv::dotenv;
use std::env;
use serde_json::Value;
use anyhow::Result;


pub struct AiRequest{
    system_prompt: String,
    input: String,
    client: Client,
}


impl AiRequest{
   pub fn new(system_prompt: &str, input: &str) -> Self{
       Self {
           system_prompt: system_prompt.to_string(),
           input: input.to_string(),
           client: Client::new(),

       }
    }
    
   pub async fn generate_text(&self) -> Result<String, reqwest::Error>{
        dotenv().ok();
        let api_key = env::var("OPENROUTER_API_KEY").expect("OPENROUTER_API_KEY not set in .env");
        let body = json!({
            "model": "mistralai/mistral-small-3.1-24b-instruct:free",
            "messages": [
            {
                "role": "system",
                "content": self.system_prompt
            },
            {
                "role": "user",
                "content": self.input 
            }
        ]
        });
        let response = self.client.post("https://openrouter.ai/api/v1/chat/completions")
            .header("Content-Type", "application/json")
            .header("Authorization", format!("Bearer {api_key}"))
            .json(&body)
            .send()
            .await?;

       let response_text = response.text().await?;

       Ok(response_text)




   }

    pub async fn geminie(&self) -> Result<String>{

        dotenv().ok();
        let api_key = env::var("GEMEINI_API_KEY").expect("GEMEINI_API_KEY not set in .env");

        let url = "https://generativelanguage.googleapis.com/v1beta/models/gemini-2.5-flash-lite:generateContent";

        let client = Client::new();

        let body = json!({
            "systemInstruction": {
                "parts": [
                    { "text": self.system_prompt }
                ]
            },
            "contents": [
                {
                    "role": "user",
                    "parts": [
                        { "text": self.input }
                    ]
                }
            ]
        });

        let response = client
            .post(url)
            .header("Content-Type", "application/json")
            .header("x-goog-api-key", api_key)
            .json(&body)
            .send()
            .await
            .expect("Request failed");

        let response_text = response.text().await.expect("Failed to read response");
        
        let json: Value = serde_json::from_str(&response_text)?;
        let text = json["candidates"][0]["content"]["parts"][0]["text"].as_str().unwrap_or("").to_string();
        println!("{text}");


        Ok(text)


    } 
    
}
