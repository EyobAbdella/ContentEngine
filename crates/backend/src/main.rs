use std::collections::HashMap;
use axum::{routing::get, Json, Router, extract::Query};
use scraper::{Html, Selector};
use serde::Serialize;
use chrono::{Local, NaiveDate};
use ai_engine::AiRequest;
use shared::constants::SYSTEM_PROMPT;

#[derive(Serialize)]
struct Article {
    title: String,
    link: String,
}

#[derive(Serialize)]
#[allow(dead_code)]
struct ArticleDetail{
    title: String,
    body: String,
    image: String,
}

fn extract_articles(html: &str) -> Vec<(String, String)> {
    let document = Html::parse_document(html);
    let selector = Selector::parse("a.responsive-card__wrapper").unwrap();
    let title_selector = Selector::parse("h3.responsive-card__title").unwrap();

    document
        .select(&selector)
        .filter_map(|el| {
            let title = el
                .select(&title_selector)
                .next()
                .map(|t| t.text().collect::<Vec<_>>().join("").trim().to_string())?;
            let link = el.value().attr("href")?;
            let full_link = if link.starts_with("http") {
                link.to_string()
            } else {
                format!("https://www.arsenal.com{}", link)
            };
            Some((title, full_link))
        })
        .collect()
}

async fn fetch_page(url: &str) -> Result<String, String> {
    let body = reqwest::get(url).await
        .map_err(|e| e.to_string())?
        .text().await
        .map_err(|e| e.to_string())?;
    Ok(body)
}

async fn is_today_article(url: &str) -> Result<bool, String> {
    let body = fetch_page(url).await?;
    let document = Html::parse_document(&body);
    let date_selector = Selector::parse("span.article-card-header__date").unwrap();

    let date_text = match document.select(&date_selector).next() {
        Some(el) => el.text().collect::<Vec<_>>().join("").trim().to_string(),
        None => return Ok(false),
    };

    let article_date = match NaiveDate::parse_from_str(&date_text, "%d %b %Y") {
        Ok(d) => d,
        Err(_) => return Ok(false),
    };

    Ok(article_date == Local::now().date_naive())
}


async fn get_detail_news(Query(params): Query<HashMap<String, String>>) -> Json<serde_json::Value> {


    let url = match params.get("link") {
        Some(url) => url,
        None => return Json(serde_json::json!({"error": "No link provided"})),
    };

    let body = match fetch_page(url).await {
        Ok(b) => b,
        Err(e) => return Json(serde_json::json!({"error": format!("fetch_page error: {e}")})),
    };

    let (article_title, article_body, article_image) = {
        let document = Html::parse_document(&body);
        let article_body_selector = Selector::parse("div.article-body").unwrap();
        let article_title_selector = Selector::parse("span.article-card-header__title-words").unwrap();
        let article_image_selector = Selector::parse("picture source").unwrap();

        let body = document
            .select(&article_body_selector)
            .next()
            .map(|text| text.text().collect::<Vec<_>>().join("").trim().to_string())
            .unwrap_or_default();
        let title = document
            .select(&article_title_selector)
            .next()
            .map(|text| text.text().collect::<Vec<_>>().join("").trim().to_string())
            .unwrap_or_default();
        let image = document
            .select(&article_image_selector)
            .next()
            .and_then(|el| el.value().attr("srcset"))
            .map(|src| if src.starts_with("http") { src.to_string() } else { format!("https://www.arsenal.com{}", src) })
            .unwrap_or_default();

        (title, body, image)
    }; 

    let ai_input = format!("title: {}\nbody: {}", article_title, article_body);

    let ai_request = AiRequest::new(&SYSTEM_PROMPT, &ai_input);

    let ai_response = match ai_request.generate_text().await {
        Ok(resp) => resp,
        Err(e) => format!("AI generation error: {e}"),
    };

    let outer: serde_json::Value = serde_json::from_str(&ai_response)
    .expect("Invalid provider JSON");

    let content = outer["choices"][0]["message"]["content"]
        .as_str()
        .unwrap_or("")
        .trim();

    let inner_json: serde_json::Value =
        serde_json::from_str(content).unwrap_or_else(|_| {
            serde_json::json!({
                "error": "AI did not return valid JSON",
                "raw": content
            })
        });

    Json(inner_json)
}



async fn get_news() -> Json<Vec<Article>> {
    let url = "https://www.arsenal.com/news?field_article_arsenal_team_value=men&revision_information=";

    let body = match fetch_page(url).await {
        Ok(b) => b,
        Err(e) => {
            println!("Failed to fetch page: {e}");
            return Json(Vec::new());
        }
    };

    let articles_to_check = extract_articles(&body);

    let mut articles = Vec::new();
    for (title, link) in articles_to_check {
        if let Ok(true) = is_today_article(&link).await {
            articles.push(Article { title, link });
        }
    }

    Json(articles)
}

#[tokio::main]
async fn main() {
    let app = Router::new().route("/", get(get_news))
        .route("/detail", get(get_detail_news));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000")
        .await
        .expect("failed to bind tcp listener");

    println!("Server running at localhost:8000");
    axum::serve(listener, app).await.expect("failed to start server");
}

