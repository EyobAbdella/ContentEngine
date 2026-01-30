mod reels;
use dotenvy::dotenv;
use teloxide::prelude::*;
use std::env;
use reels::ReelDownloader;




fn main(){
    let downloader = ReelDownloader::new();
    let shortcode = downloader.extract_shortcode("https://www.instagram.com/reel/DQvTzG3DCDw/?igsh=aDVwenZwNzM0dHR0");
    let data =  downloader.fetch_metadata(&shortcode); 

    println!("data: {:#?}", data);
}
