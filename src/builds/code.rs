use base64::{Engine, engine::general_purpose::STANDARD};
use prost::Message;

use super::{Build, STAGES};

/// https://github.com/SteamDatabase/GameTracking-Deadlock/blob/master/Protobufs/citadel_gcmessages_common.proto
#[derive(Message)]
struct HeroBuild {
    #[prost(uint32, required, tag = "1")]
    hero_build_id: u32,
    #[prost(uint32, required, tag = "2")]
    hero_id: u32,
    #[prost(uint32, required, tag = "3")]
    author_account_id: u32,
    #[prost(uint32, required, tag = "4")]
    last_updated_timestamp: u32,
    #[prost(string, required, tag = "5")]
    name: String,
    #[prost(string, required, tag = "6")]
    description: String,
    #[prost(uint32, required, tag = "7")]
    language: u32,
    #[prost(uint32, required, tag = "8")]
    version: u32,
    #[prost(message, required, tag = "10")]
    details: Details,
}

#[derive(Message)]
struct Details {
    #[prost(message, repeated, tag = "1")]
    categories: Vec<Category>,
}

#[derive(Message)]
struct Category {
    #[prost(message, repeated, tag = "1")]
    mods: Vec<Entry>,
    #[prost(string, tag = "2")]
    name: String,
    #[prost(float, tag = "4")]
    width: f32,
    #[prost(float, tag = "5")]
    height: f32,
    #[prost(bool, tag = "6")]
    optional: bool,
}

#[derive(Message)]
struct Entry {
    #[prost(uint32, tag = "1")]
    ability_id: u32,
}

impl Build {
    pub fn code(&self) -> Result<String, &'static str> {
        self.validate()?;
        let categories = self
            .stages
            .iter()
            .enumerate()
            .filter(|(_, items)| !items.is_empty())
            .map(|(i, items)| Category {
                name: STAGES[i].into(),
                mods: items
                    .iter()
                    .map(|&ability_id| Entry { ability_id })
                    .collect(),
                width: 1000.,
                height: 76. + 125. * items.len().div_ceil(11) as f32,
                optional: i == STAGES.len() - 1,
            })
            .collect();
        let message = HeroBuild {
            hero_build_id: 3,
            hero_id: self.hero,
            author_account_id: 0,
            last_updated_timestamp: chrono::Utc::now().timestamp() as u32,
            name: self.name.trim().to_owned(),
            description: String::new(),
            language: 0,
            version: 0,
            details: Details { categories },
        };
        if message.encoded_len() > 16_000 {
            return Err("Build exceeds Deadlock's 16,000 byte limit.");
        }
        let compressed = zstd::bulk::compress(&message.encode_to_vec(), 3)
            .map_err(|_| "Could not compress this build.")?;
        Ok(STANDARD.encode(compressed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_is_a_single_native_build_with_ordered_categories_and_unsigned_item_ids() {
        let mut build = Build::default();
        assert!(build.code().is_err());
        build.name = " Singularity ".into();
        assert!(build.code().is_err());
        build.add(0, 968099481);
        build.add(0, 7409189);
        build.add(3, 3577481646);
        let code = build.code().unwrap();
        let compressed = STANDARD.decode(code).unwrap();
        let bytes = zstd::bulk::decompress(&compressed, 16_000).unwrap();
        assert_eq!(&bytes[..6], &[8, 3, 16, 11, 24, 0]);
        let message = HeroBuild::decode(bytes.as_slice()).unwrap();
        assert_eq!(message.name, "Singularity");
        let groups = message.details.categories;
        assert_eq!(groups.len(), 2);
        assert_eq!(groups[0].name, "Early game");
        assert_eq!(groups[0].mods[0].ability_id, 968099481);
        assert_eq!(groups[0].mods[1].ability_id, 7409189);
        assert!(!groups[0].optional);
        assert_eq!(groups[1].mods[0].ability_id, 3577481646);
        assert!(groups[1].optional);
    }
}
