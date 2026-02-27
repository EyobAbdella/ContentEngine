use reqwest::Client;
use serde_json::json;
use dotenv::dotenv;
use std::env;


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
            "model": "nvidia/nemotron-3-nano-30b-a3b:free",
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
    
}
