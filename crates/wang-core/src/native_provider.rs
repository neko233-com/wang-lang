//! Internal versioned authority for existing stock native providers. No new Wang API.
pub const VERSION: u32 = 2;
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Family { Surface, Window, Font, AudioOutputCapability }
impl Family {
    pub fn supports(self, stock: bool, apple: bool, win: bool) -> bool {
        stock && match self { Self::Surface => apple || win, Self::Window => apple || win, Self::Font => apple, Self::AudioOutputCapability => apple }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arg { I32, I64, String, Bytes }
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Operation {
    pub name: &'static str, pub family: Family, pub wbc_id: u32,
    pub symbol: &'static str, pub args: &'static [Arg],
}
use Arg::*;
use Family::*;
macro_rules! op { ($family:ident,$id:literal,$name:literal,$symbol:literal,$($arg:ident),+) => {
    Operation { family: $family, wbc_id: $id, name: concat!("Sys.",$name), symbol: $symbol, args: &[$($arg),+] }
}; }
pub const OPERATIONS: &[Operation] = &[
    op!(Surface,811,"GuiSurfaceOpen","wang_gui_surface_open",I32,I32,I32,I32),
    op!(Surface,812,"GuiSubmitFrame","wang_gui_submit_frame",I64,Bytes),
    op!(Surface,813,"GuiReadback","wang_gui_readback",I64,I64),
    op!(Surface,814,"GuiSurfaceClose","wang_gui_surface_close",I64),
    op!(Surface,822,"GuiTextureUpload","wang_gui_texture_upload",I64,I32,I32,Bytes),
    op!(Surface,823,"GuiTextureClose","wang_gui_texture_close",I64,I64),
    op!(Window,933,"GuiCpuWindowOpen","wang_gui_cpu_window_open",I32,I32,String,I32),
    op!(Window,934,"GuiWindowInfo","wang_gui_window_info",I64),
    op!(Window,935,"GuiWindowPoll","wang_gui_window_poll",I64,I64,I32),
    op!(Window,936,"GuiWindowClose","wang_gui_window_close",I64),
    op!(Window,937,"GuiCpuWindowBegin","wang_gui_cpu_window_begin",I64,Bytes),
    op!(Window,938,"GuiCpuWindowWriteTile","wang_gui_cpu_window_write_tile",I64,I64,I64,I32,Bytes),
    op!(Window,939,"GuiCpuWindowCommit","wang_gui_cpu_window_commit",I64,I64,I64),
    op!(Window,940,"GuiCpuWindowCancel","wang_gui_cpu_window_cancel",I64,I64,I64),
    op!(Window,941,"GuiCpuWindowReadbackTile","wang_gui_cpu_window_readback_tile",I64,I64,I64,I32),
    op!(Window,942,"GuiWindowResize","wang_gui_window_resize",I64,I32,I32),
    op!(Window,943,"GuiWindowSetIcon","wang_gui_window_set_icon",I64,Bytes),
    op!(Window,944,"GuiWindowAppDirectory","wang_gui_window_app_directory",I64),
    op!(Font,852,"FontFaceBegin","wang_font_face_begin",I64,String,I32),
    op!(Font,853,"FontFaceAppend","wang_font_face_append",I64,I64,Bytes),
    op!(Font,854,"FontFaceFinish","wang_font_face_finish",I64),
    op!(Font,855,"FontFaceAbort","wang_font_face_abort",I64),
    op!(Font,856,"FontFaceClose","wang_font_face_close",I64),
    op!(Font,857,"FontFaceInfo","wang_font_face_info",I64),
    op!(Font,858,"FontFaceShape","wang_font_face_shape",I64,I32,I32,I32,String,Bytes,String,I32),
    op!(Font,859,"FontFaceRaster","wang_font_face_raster",I64,I32,I32,I32,I32,I32),
    op!(Font,930,"FontFaceOutline","wang_font_face_outline",I64,I32),
    op!(Font,931,"FontFaceRasterRegion","wang_font_face_raster_region",I64,I32,I32,I32,I32,I32,I32,I32,I32,I32),
    op!(Font,932,"FontFaceShapeAtSize","wang_font_face_shape_at_size",I64,I32,I32,I32,String,Bytes,String,I32),
    op!(AudioOutputCapability,946,"AudioOutputDefaultAvailability","wang_audio_output_default_availability",I32),
];
pub fn lookup(name: &str) -> Option<&'static Operation> { OPERATIONS.iter().find(|op| op.name == name) }
#[cfg(not(target_arch = "wasm32"))]
pub mod lease;
