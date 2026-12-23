//! Minimal PDF files.

use image::GrayImage;

/// PDF file made of numbered objects.
pub struct Writer {
    objects: Vec<Vec<u8>>,
    pages: Vec<usize>,
}

impl Writer {
    pub fn new() -> Self {
        // The first two are the catalog and the list of pages.
        Self {
            objects: vec![Vec::new(); 2],
            pages: Vec::new(),
        }
    }

    pub fn object(&mut self, content: impl Into<Vec<u8>>) -> usize {
        self.objects.push(content.into());
        self.objects.len()
    }

    pub fn stream(&mut self, attributes: &str, data: &[u8]) -> usize {
        let mut object = format!("<<{attributes}/Length {}>>stream\n", data.len()).into_bytes();
        object.extend(data);
        object.extend(b"\nendstream");
        self.object(object)
    }

    pub fn image(&mut self, image: &GrayImage) -> usize {
        self.encoded_image(image.dimensions(), "", image.as_raw())
    }

    pub fn encoded_image(&mut self, size: (u32, u32), attributes: &str, data: &[u8]) -> usize {
        let (width, height) = size;
        let attributes = format!(
            "/Type/XObject/Subtype/Image/Width {width}/Height {height}/BitsPerComponent 8\
             /ColorSpace/DeviceGray{attributes}"
        );
        self.stream(&attributes, data)
    }

    /// Adds a page. Image number n is called /In in the content.
    pub fn page(&mut self, size: (u32, u32), attributes: &str, content: &str) {
        let content_id = self.stream("", content.as_bytes());
        let images: String = (1..=self.objects.len())
            .filter(|n| content.contains(&format!("/I{n} ")))
            .map(|n| format!("/I{n} {n} 0 R"))
            .collect();
        let (width, height) = size;
        let page = self.object(format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 {width} {height}]/Contents {content_id} 0 R\
             /Resources<</XObject<<{images}>>>>{attributes}>>"
        ));
        self.pages.push(page);
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.objects[0] = b"<</Type/Catalog/Pages 2 0 R>>".into();
        let pages = self.pages.iter().map(|page| format!("{page} 0 R "));
        self.objects[1] = format!(
            "<</Type/Pages/Count {}/Kids[{}]>>",
            self.pages.len(),
            pages.collect::<String>()
        )
        .into_bytes();
        let mut file = b"%PDF-1.7\n".to_vec();
        let mut table = format!("xref\n0 {}\n0000000000 65535 f \n", self.objects.len() + 1);
        for (number, object) in (1..).zip(&self.objects) {
            table.push_str(&format!("{:010} 00000 n \n", file.len()));
            file.extend(format!("{number} 0 obj\n").bytes());
            file.extend(object);
            file.extend(b"\nendobj\n");
        }
        let start = file.len();
        file.extend(table.bytes());
        file.extend(
            format!(
                "trailer<</Size {}/Root 1 0 R>>\nstartxref\n{start}\n%%EOF",
                self.objects.len() + 1
            )
            .bytes(),
        );
        file
    }
}
