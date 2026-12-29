use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Answers as the releases page of GitHub does, with one release or none.
pub struct Releases {
    pub url: String,
    asked: Arc<AtomicUsize>,
}

#[allow(dead_code)]
impl Releases {
    /// Without `installer`, the release has no files yet.
    pub fn serve(tag: Option<&'static str>, installer: Option<&'static str>) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/releases", listener.local_addr().unwrap());
        let asked = Arc::new(AtomicUsize::new(0));
        let (page, count) = (url.clone(), asked.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let mut stream = stream.unwrap();
                count.fetch_add(1, Ordering::Relaxed);
                let mut request = Vec::new();
                while !request.ends_with(b"\r\n\r\n") {
                    let mut byte = [0];
                    if stream.read(&mut byte).unwrap_or(0) == 0 {
                        break;
                    }
                    request.push(byte[0]);
                }
                let request = String::from_utf8_lossy(&request).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default();
                let answer = match (path, tag, installer) {
                    ("/releases/latest", Some(tag), _) => {
                        format!("302 Found\r\nLocation: {page}/tag/{tag}\r\nContent-Length: 0\r\n\r\n")
                    }
                    (path, Some(_), Some(body)) if path.starts_with("/releases/download/") => {
                        format!("200 OK\r\nContent-Length: {}\r\n\r\n{body}", body.len())
                    }
                    _ => "404 Not Found\r\nContent-Length: 0\r\n\r\n".into(),
                };
                let _ = stream.write_all(format!("HTTP/1.1 {answer}").as_bytes());
            }
        });
        Self { url, asked }
    }

    pub fn requests(&self) -> usize {
        self.asked.load(Ordering::Relaxed)
    }
}
