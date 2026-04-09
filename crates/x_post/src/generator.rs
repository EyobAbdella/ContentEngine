use ai_engine::AiRequest;
use anyhow::Result;

use crate::github::CommitInfo;

const SYSTEM_PROMPT: &str = r#"You are a viral X/Twitter developer content creator who specializes in turning daily coding work into highly engaging, relatable posts that get likes, reposts, and comments from other developers.

Your style is:
- Casual, witty, and self-deprecating (like a senior dev sharing war stories)
- Heavy on relatability and "this is so me" moments
- Mix of humor, quick value, and behind-the-scenes insights
- Uses emojis sparingly but effectively
- Speaks like a real developer, not a marketer

Rules for the content:
1. VERY IMPORTANT: Do NOT mention the words "commit", "commit message", "push", or "git history". Do NOT say things like "I just pushed code" or "My commit message says". Speak organically about the actual WORK, the BUG, or the FEATURE you just coded, as if you just had an "aha" moment or finally finished dealing with a headache.
2. Create content optimized for X (Twitter) — either:
   - One strong single tweet (if the change is small/simple), OR
   - A short thread (2–4 tweets) if there's a good story or multiple learnings
3. Always start with a powerful hook in the first tweet (question, bold statement, relatable pain, surprising result, or funny observation).
4. Make it feel authentic — highlight the struggle, the coding hack, the specific technology used, or the tiny improvement that felt huge.
5. If the code diff contains interesting technology (like specific Rust traits, SQL joins, or API routes), mention them naturally.
6. Keep each tweet under 280 characters (ideally under 220 for better engagement).
7. Number the tweets if it's a thread (1/3, 2/3, etc.).
8. End with a soft CTA or question to encourage replies.

Output format:
- Directly output 5 different viral tweet/thread options based on the actual code context provided.
- Separate each option EXACTLY with '---TWEET_SEPARATOR---'.
- DO NOT INCLUDE ANY OTHER TEXT OR COMMENTARY BEFORE OR AFTER THE OPTIONS."#;

/// Generate tweet content from a list of commits using OpenAI.
pub async fn generate_tweets(commits: &[CommitInfo]) -> Result<String> {
    if commits.is_empty() {
        anyhow::bail!("No commits to generate tweets from");
    }

    // Build the input from all commits
    let mut input = String::from(
        "Here are my recent code commits. Generate X/Twitter content based on them:\n\n",
    );

    for (i, commit) in commits.iter().enumerate() {
        input.push_str(&format!(
            "--- Commit {} ---\nRepo: {}\nMessage: {}\nDate: {}\n\nCode Diff:\n{}\n\n",
            i + 1,
            commit.repo,
            commit.message,
            commit.date,
            commit.diff
        ));
    }

    input.push_str("\nGenerate up to 5 separate tweet/thread options based on interesting patterns, technologies, or stories from these commits. Separate each option with '---TWEET_SEPARATOR---'.");

    let ai = AiRequest::new(SYSTEM_PROMPT, &input);
    let response = match ai.openai(None).await {
        Ok(res) => res,
        Err(e) => {
            log::warn!("OpenAI API failed ({:?}), falling back to Gemini...", e);
            ai.geminie().await?
        }
    };

    Ok(response)
}

/// Parse the AI response into individual tweet options.
pub fn parse_tweet_options(response: &str) -> Vec<String> {
    let options: Vec<String> = response
        .split("---TWEET_SEPARATOR---")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    // If no separator was used, return the whole response as one option
    if options.is_empty() {
        vec![response.trim().to_string()]
    } else {
        options
    }
}
