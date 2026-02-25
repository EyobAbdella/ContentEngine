use axum::{routing::get, Json, Router};
use scraper::{Html, Selector};
use serde::Serialize;
use chrono::{Local, NaiveDate};

#[derive(Serialize)]
struct Article {
    title: String,
    link: String,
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

#[axum::debug_handler]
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
    let app = Router::new().route("/", get(get_news));

    let listener = tokio::net::TcpListener::bind("0.0.0.0:8000")
        .await
        .unwrap();

    println!("Server running at localhost:8000");
    axum::serve(listener, app).await.unwrap();
}
