use lopdf::{
    Document, Object, Stream, StringFormat,
    content::{Content, Operation},
    dictionary,
};

/// Builds a synthetic text-based PDF in memory with one page per entry in `pages_lines`.
pub fn build_text_pdf(pages_lines: &[&[&str]]) -> Vec<u8> {
    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();

    let font_id = doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type1",
        "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });

    let resources_id = doc.add_object(dictionary! {
        "Font" => dictionary! {
            "F1" => font_id,
        },
    });

    let mut page_ids = Vec::with_capacity(pages_lines.len());
    for lines in pages_lines {
        let mut ops = Vec::new();
        ops.push(Operation::new("BT", vec![]));
        ops.push(Operation::new("Tf", vec!["F1".into(), 11.into()]));
        ops.push(Operation::new("Td", vec![50.into(), 760.into()]));
        for (idx, line) in lines.iter().enumerate() {
            if idx > 0 {
                ops.push(Operation::new("Td", vec![0.into(), (-16).into()]));
            }
            let encoded = encode_win_ansi(line);
            ops.push(Operation::new(
                "Tj",
                vec![Object::String(encoded, StringFormat::Literal)],
            ));
        }
        ops.push(Operation::new("ET", vec![]));

        let content = Content { operations: ops };
        let content_bytes = content.encode().expect("PDF content stream encodes");
        let content_id = doc.add_object(Stream::new(dictionary! {}, content_bytes));

        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
            "Resources" => resources_id,
            "Contents" => content_id,
        });
        page_ids.push(page_id);
    }

    let kids: Vec<Object> = page_ids.into_iter().map(Object::Reference).collect();
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => pages_lines.len() as i64,
        }),
    );

    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    doc.trailer.set("Root", catalog_id);

    let mut buf = Vec::new();
    doc.save_to(&mut buf).expect("PDF serializes to memory");
    buf
}

/// Builds a synthetic PDF containing an `/Encrypt` trailer dictionary to test rejection.
pub fn build_encrypted_marker_pdf() -> Vec<u8> {
    let mut doc = Document::load_mem(&build_text_pdf(&[&["Encrypted Invoice RE-1000"]]))
        .expect("load synthetic pdf");
    let encrypt_id = doc.add_object(dictionary! {
        "Filter" => "Standard",
        "V" => 2,
        "R" => 3,
        "Length" => 128,
        "P" => -4,
        "O" => Object::String(vec![0u8; 32], StringFormat::Literal),
        "U" => Object::String(vec![0u8; 32], StringFormat::Literal),
    });
    doc.trailer.set("Encrypt", encrypt_id);
    let mut buf = Vec::new();
    doc.save_to(&mut buf).expect("save encrypted marker pdf");
    buf
}

fn encode_win_ansi(input: &str) -> Vec<u8> {
    input
        .chars()
        .map(|ch| match ch {
            '€' => 0x80,
            'Ä' => 0xC4,
            'Ö' => 0xD6,
            'Ü' => 0xDC,
            'ß' => 0xDF,
            'ä' => 0xE4,
            'ö' => 0xF6,
            'ü' => 0xFC,
            c if c.is_ascii() => c as u8,
            _ => b'?',
        })
        .collect()
}
