
pub(crate) use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{BufReader, Write},
    path::{Path, PathBuf},
    sync::mpsc,
};

pub(crate) use bevy::{core_pipeline::fxaa::Fxaa, ecs::system::SystemParam, image::{ImageAddressMode, ImageLoaderSettings, ImageSampler, ImageSamplerDescriptor}, input::keyboard::Key, pbr::NotShadowCaster, render::{camera::RenderTarget, mesh::{MeshAabb, VertexAttributeValues}}};
pub(crate) use bevy::{
    asset::RenderAssetUsages, color::{self}, math::VectorSpace, pbr::{CascadeShadowConfig, CascadeShadowConfigBuilder}, prelude::*, reflect::TypePath, render::{
        mesh::{Indices, PrimitiveTopology}, render_resource::{AsBindGroup, ShaderRef}, view::{screenshot::{Screenshot, ScreenshotCaptured}, RenderLayers}
    }, scene::{SceneInstance, SceneRoot}
};
pub(crate) use bevy::window::{PrimaryWindow, Window};
pub(crate) use bevy::dev_tools::fps_overlay::FpsOverlayConfig;
pub(crate) use bevy::ui::RelativeCursorPosition;
pub(crate) use bevy::render::render_resource::*;

pub(crate) use bevy::input::keyboard::{KeyCode, KeyboardInput};
pub(crate) use bevy::input::ButtonState;

pub(crate) use bevy_panorbit_camera::*;
pub(crate) use noisy_bevy;
pub(crate) use earcutr::earcut;
pub(crate) use geo::*;
pub(crate) use noise::{NoiseFn, Perlin};
pub(crate) use meshopt::{SimplifyOptions, VertexDataAdapter, simplify::simplify};

pub(crate) use itertools::Itertools;
pub(crate) use rand::{Rng, SeedableRng, seq::IndexedRandom};
pub(crate) use serde::Serialize;
pub(crate) use serde_json::Value;
pub(crate) use tracing::{error, info, warn};
pub(crate) use std::process::Command;

// Re-export every module so the split modules can keep using the
// flat namespace of the original single-file implementation.
pub(crate) use crate::components::*;
pub(crate) use crate::config::*;
pub(crate) use crate::heatmaps::*;
pub(crate) use crate::lod::*;
pub(crate) use crate::materials::*;
pub(crate) use crate::metrics::overlays::*;
pub(crate) use crate::metrics::skyline::*;
pub(crate) use crate::metrics::svf::*;
pub(crate) use crate::metrics::views::*;
pub(crate) use crate::metrics::voxel_metrics::*;
pub(crate) use crate::optimizer::cmaes::*;
pub(crate) use crate::optimizer::objective::*;
pub(crate) use crate::optimizer::runner::*;
pub(crate) use crate::output::*;
pub(crate) use crate::plants::*;
pub(crate) use crate::scene::cameras::*;
pub(crate) use crate::scene::grass::*;
pub(crate) use crate::scene::setup::*;
pub(crate) use crate::screenshots::*;
pub(crate) use crate::species::*;
pub(crate) use crate::metrics::acoustics::*;
pub(crate) use crate::ui::*;
pub(crate) use crate::util::*;
pub(crate) use crate::voxels::*;
