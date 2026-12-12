//! Android entry points and lifecycle host for Sudoku Legacy.

pub use sudoku_legacy_core::SudokuLegacy;

#[cfg(target_os = "android")]
mod android_host {
    use std::collections::BTreeMap;
    use std::sync::Arc;

    use mp_android::{AndroidApp, AndroidAssetSource, AndroidPlatform, Game};
    use mp_audio::AudioHandle;
    use mp_core::FixedClock;
    use mp_platform::{
        AssetSource, AudioFocus, EngineShim, LifecycleEvent, PlatformEvent, StorageReply,
        UiCommand, decode_reply,
    };
    use mp_render::{FrameStatus, RenderManager};
    use mp_render_2d::{
        CameraView, Font, QuadBatch, QuadInstance, Renderer2D, Texture2D, fit_viewport,
    };
    use mp_runtime::{GameApp, GamePlugin, TouchEvent};
    use mp_schema::validate_scene;
    use sudoku_legacy_core::{
        HapticCue, SAVE_KEY, SAVE_MAX_BYTES, SudokuLegacy, apply_loaded_save,
        haptic_primitive_for_cue, on_back_press, on_focus_lost, take_pending_haptics,
        take_pending_save,
    };

    const SCENE_PATH: &str = "scenes/main.scene.json";

    pub struct AndroidSudokuHost {
        app: GameApp,
        shim: EngineShim<AndroidPlatform>,
        renderer: Option<Renderer2D>,
        textures: BTreeMap<u32, Texture2D>,
        batch: QuadBatch,
        quads: Vec<QuadInstance>,
        clock: FixedClock,
        paused: bool,
        audio_focus_held: bool,
        ducked: bool,
        save_loaded: bool,
        save_buf: [u8; SAVE_MAX_BYTES],
    }

    impl AndroidSudokuHost {
        pub fn new(android: &AndroidApp) -> Self {
            let source: Arc<dyn AssetSource> =
                Arc::new(AndroidAssetSource::new(android.asset_manager()));
            let text = source
                .read_string(std::path::Path::new(SCENE_PATH))
                .expect("APK contains scenes/main.scene.json");
            let scene = validate_scene(SCENE_PATH, &text).expect("packaged scene is valid");
            let plugin = SudokuLegacy;
            let mut app =
                GameApp::from_scene_with_source_and_plugin(scene, 42, source, SCENE_PATH, &plugin)
                    .expect("packaged Sudoku Legacy assets load");
            if let Some(bank) = plugin.audio_bank() {
                match AudioHandle::new(bank) {
                    Ok(audio) => app.set_audio(audio),
                    Err(err) => log::warn!("audio init failed: {err}"),
                }
            }
            app.run_ticks(1);

            Self {
                app,
                shim: EngineShim::new(AndroidPlatform::new(android.clone())),
                renderer: None,
                textures: BTreeMap::new(),
                batch: QuadBatch::with_capacity(4096),
                quads: Vec::with_capacity(4096),
                clock: FixedClock::new(),
                paused: true,
                audio_focus_held: true,
                ducked: false,
                save_loaded: false,
                save_buf: [0u8; SAVE_MAX_BYTES],
            }
        }

        fn flush_pending_save(&mut self) {
            if let Some(len) = take_pending_save(&mut self.app, &mut self.save_buf) {
                self.shim.storage_save(SAVE_KEY, &self.save_buf[..len]);
            }
        }

        fn flush_pending_haptics(&mut self) {
            let mut cues = [HapticCue::InputTap; 8];
            let count = take_pending_haptics(&mut self.app, &mut cues);
            for &cue in &cues[..count] {
                let (primitive, intensity) = haptic_primitive_for_cue(cue);
                self.shim.haptics().play_primitive(primitive, intensity);
            }
        }

        fn ensure_renderer(&mut self, renderer: &mut RenderManager) -> bool {
            let Some(format) = renderer.surface_format() else {
                return false;
            };
            if self
                .renderer
                .as_ref()
                .is_some_and(|current| current.format() == format)
            {
                return true;
            }
            let Some(gpu) = renderer.gpu() else {
                return false;
            };
            let Ok(mut next) = Renderer2D::new(&gpu.device, &gpu.queue, format) else {
                return false;
            };
            let Some(source) = self.app.asset_source().cloned() else {
                return false;
            };
            let mut textures = BTreeMap::new();
            for asset in self.app.font_assets() {
                let Ok(font) = Font::load_from_source(
                    &gpu.device,
                    &gpu.queue,
                    source.as_ref(),
                    &asset.meta_path,
                ) else {
                    return false;
                };
                let slot = next.register_texture(&gpu.device, &font.texture.view);
                if slot != asset.texture_slot_id {
                    return false;
                }
                textures.insert(slot, font.texture);
            }
            self.renderer = Some(next);
            self.textures = textures;
            true
        }
    }

    impl Game for AndroidSudokuHost {
        fn on_lifecycle(&mut self, event: LifecycleEvent) {
            match event {
                LifecycleEvent::InsetsChanged(insets) => {
                    self.app.set_safe_area(insets);
                }
                LifecycleEvent::Resume | LifecycleEvent::FocusGained => {
                    if matches!(event, LifecycleEvent::Resume) && !self.save_loaded {
                        self.save_loaded = true;
                        self.shim.storage_read(SAVE_KEY);
                    }
                    self.paused = false;
                    if self.ducked
                        && let Some(audio) = self.app.audio_mut()
                        && let Err(err) = audio.set_master_gain(0.2)
                    {
                        log::warn!("audio duck restore failed: {err}");
                    }
                }
                LifecycleEvent::FocusLost
                | LifecycleEvent::Pause
                | LifecycleEvent::Stop
                | LifecycleEvent::Destroy => {
                    self.paused = true;
                    on_focus_lost(&mut self.app);
                    self.flush_pending_save();
                    self.shim.storage().flush();
                }
                _ => {}
            }
        }

        fn update(&mut self, delta_seconds: f32) {
            let steps = self.clock.advance(f64::from(delta_seconds));
            for _ in 0..steps {
                self.app.step();
                self.flush_pending_save();
                self.flush_pending_haptics();
            }
        }

        fn render(&mut self, _renderer: &mut RenderManager) {}

        fn present(&mut self, renderer: &mut RenderManager) -> Option<FrameStatus> {
            if !self.ensure_renderer(renderer) {
                return None;
            }
            let canvas = self.app.canvas_size();
            let camera: CameraView = self.app.camera_view();
            let viewport = renderer
                .size()
                .map(|(w, h)| fit_viewport(w, h, canvas.0 as f32 / canvas.1.max(1) as f32));
            renderer.set_clear_color(self.app.clear_color());
            self.app.quads_into(&mut self.quads);
            self.batch.clear();
            self.batch.extend(self.quads.iter().copied());
            let renderer2d = self.renderer.as_mut().expect("renderer initialized");
            let batch = &mut self.batch;
            Some(renderer.render_frame_with(|ctx| {
                renderer2d.render(
                    ctx.device,
                    ctx.queue,
                    ctx.encoder,
                    ctx.view,
                    canvas,
                    camera,
                    viewport,
                    batch,
                );
            }))
        }

        fn on_device_lost(&mut self) {
            self.renderer = None;
            self.textures.clear();
        }

        fn canvas_size(&self) -> Option<(u32, u32)> {
            Some(self.app.canvas_size())
        }

        fn push_touch_event(&mut self, event: TouchEvent) {
            self.app.push_touch_event(event);
        }

        fn on_platform_event(&mut self, event: PlatformEvent) {
            match event {
                PlatformEvent::AudioFocus(focus) => {
                    let Some(audio) = self.app.audio_mut() else {
                        return;
                    };
                    match focus {
                        AudioFocus::Gain => {
                            self.audio_focus_held = true;
                            self.ducked = false;
                            if let Err(err) = audio.set_master_gain(1.0) {
                                log::warn!("audio gain restore failed: {err}");
                            }
                            if !self.paused
                                && let Err(err) = audio.resume()
                            {
                                log::warn!("audio resume after focus gain failed: {err}");
                            }
                        }
                        AudioFocus::LossTransientCanDuck => {
                            self.audio_focus_held = true;
                            self.ducked = true;
                            if let Err(err) = audio.set_master_gain(0.2) {
                                log::warn!("audio duck failed: {err}");
                            }
                        }
                        AudioFocus::Loss
                        | AudioFocus::LossTransient
                        | AudioFocus::LossPermanent => {
                            self.audio_focus_held = false;
                            self.ducked = false;
                            if let Err(err) = audio.pause() {
                                log::warn!("audio pause on focus loss failed: {err}");
                            }
                        }
                    }
                }
                PlatformEvent::StorageEvent(payload) => {
                    if let StorageReply::Value { ref key, ref value } = decode_reply(&payload)
                        && key == SAVE_KEY
                    {
                        let _ = apply_loaded_save(&mut self.app, value);
                    }
                }
                PlatformEvent::BackPress => {
                    if !on_back_press(&mut self.app) {
                        self.shim.dispatch(UiCommand::ExitToHome);
                    } else {
                        self.flush_pending_save();
                    }
                }
                _ => {}
            }
        }

        fn can_resume_audio(&self) -> bool {
            self.audio_focus_held
        }

        fn audio_mut(&mut self) -> Option<&mut AudioHandle> {
            self.app.audio_mut()
        }
    }
}

#[cfg(target_os = "android")]
// SAFETY: GameActivity looks up the unmangled `android_main` symbol.
#[unsafe(no_mangle)]
fn android_main(app: mp_android::AndroidApp) {
    mp_android::init_logging();
    let game = android_host::AndroidSudokuHost::new(&app);
    mp_android::run(app, game);
}

#[cfg(target_os = "android")]
// SAFETY: `android_on_create` is resolved with `dlsym` from the cdylib.
#[unsafe(no_mangle)]
pub fn android_on_create(state: &mp_android::OnCreateState) {
    mp_android::init_logging();
    mp_android::on_create(state);
}
