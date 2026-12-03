use crate::{db::Result, schema::photos};
use diesel::prelude::*;
use image::{ImageFormat, ImageReader, Limits};
use std::io::{Cursor, Read};
use std::path::Path;

const MAX_BYTES: u64 = 24 * 1024 * 1024;
pub fn read_file(path: &Path) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "Nie udało się odczytać pliku.")?;
    Ok(bytes)
}
pub fn attach(c: &mut SqliteConnection, id: &str, bytes: &[u8]) -> Result<()> {
    if bytes.len() as u64 > MAX_BYTES {
        return Err("Zdjęcie może mieć najwyżej 24 MiB.".into());
    }
    let format = image::guess_format(bytes).map_err(|_| "Wybierz poprawny plik JPEG lub PNG.")?;
    let mime = match format {
        ImageFormat::Jpeg => "image/jpeg",
        ImageFormat::Png => "image/png",
        _ => return Err("Wybierz plik JPEG lub PNG.".into()),
    };
    let mut reader = ImageReader::with_format(Cursor::new(bytes), format);
    let mut limits = Limits::default();
    limits.max_image_width = Some(12000);
    limits.max_image_height = Some(12000);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    let decoded = reader
        .decode()
        .map_err(|_| "Nie można odczytać obrazu. Sprawdź plik lub wybierz mniejsze zdjęcie.")?;
    let mut preview = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(decoded.thumbnail(800, 600).to_rgb8())
        .write_to(&mut preview, ImageFormat::Jpeg)
        .map_err(|_| "Nie udało się przygotować podglądu.")?;
    diesel::insert_into(photos::table)
        .values((
            photos::animal_id.eq(id),
            photos::original.eq(bytes),
            photos::media_type.eq(mime),
            photos::preview.eq(preview.get_ref()),
        ))
        .on_conflict(photos::animal_id)
        .do_update()
        .set((
            photos::original.eq(bytes),
            photos::media_type.eq(mime),
            photos::preview.eq(preview.get_ref()),
        ))
        .execute(c)
        .map_err(|_| "Nie udało się zapisać zdjęcia.")?;
    Ok(())
}
