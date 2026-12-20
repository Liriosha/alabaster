use calcite_data::packets::play::clientbound;

use crate::writer::PacketWriter;

pub fn container_set_slot(container: i32, state_id: i32, slot: i16, item: &[u8]) -> Vec<u8> {
    let mut packet = PacketWriter::new(clientbound::CONTAINER_SET_SLOT);
    packet
        .varint(container)
        .varint(state_id)
        .i16(slot)
        .bytes(item);
    packet.finish()
}

pub fn set_cursor_item(item: &[u8]) -> Vec<u8> {
    PacketWriter::new(clientbound::SET_CURSOR_ITEM)
        .bytes(item)
        .finish()
}

pub fn open_screen(container: i32, menu_type: i32, title: &calcite_nbt::Tag) -> Vec<u8> {
    PacketWriter::new(clientbound::OPEN_SCREEN)
        .varint(container)
        .varint(menu_type)
        .nbt(title)
        .finish()
}

pub struct MerchantProgress {
    pub level: i32,
    pub xp: i32,
    pub show_progress: bool,
    pub can_restock: bool,
}

pub fn merchant_offers(container: i32, offers: &[u8], progress: &MerchantProgress) -> Vec<u8> {
    PacketWriter::new(clientbound::MERCHANT_OFFERS)
        .varint(container)
        .bytes(offers)
        .varint(progress.level)
        .varint(progress.xp)
        .bool(progress.show_progress)
        .bool(progress.can_restock)
        .finish()
}

pub fn mount_screen_open(container: i32, columns: i32, entity: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::MOUNT_SCREEN_OPEN)
        .varint(container)
        .varint(columns)
        .i32(entity)
        .finish()
}

pub fn open_book(hand: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::OPEN_BOOK)
        .varint(hand)
        .finish()
}

pub fn container_close_screen(container: i32) -> Vec<u8> {
    PacketWriter::new(clientbound::CONTAINER_CLOSE)
        .varint(container)
        .finish()
}

pub fn container_set_data(container: i32, id: i16, value: i16) -> Vec<u8> {
    PacketWriter::new(clientbound::CONTAINER_SET_DATA)
        .varint(container)
        .i16(id)
        .i16(value)
        .finish()
}
