use bevy::{
    core_pipeline::tonemapping::*,
    diagnostic::*,
    input::{common_conditions::*, mouse::*},
    platform::collections::*,
    post_process::bloom::*,
    prelude::*,
    window::*,
};
use std::ops::Sub;

/// speed in px/sec
pub const CAMERA_SPEED: f32 = 150.0;

pub const CELL_SIZE: f32 = 20.0;
pub const CELL_SCALE: f32 = 0.9;

pub const CLEAR_COLOR: Color = Color::BLACK;
pub const CELL_COLOR: Color = Color::hsl(263.08, 1.0, 0.7); // hsl(263.08, 100%, 43.33%)

pub const TIME_SCALE: f64 = 16.0;
pub const VIEW_SCALE: f32 = 32.0;

/// Tick time in seconds
pub const TICK: f64 = 0.5;

pub const NEIGHBOURS: [IVec2; 8] = [
    IVec2::new(-1, -1),
    IVec2::new(-1, 0),
    IVec2::new(-1, 1),
    IVec2::new(0, -1),
    IVec2::new(0, 1),
    IVec2::new(1, -1),
    IVec2::new(1, 0),
    IVec2::new(1, 1),
];

#[derive(Resource)]
pub struct CellsData {
    time_scale: f64,
    running: bool,
    // force process next tick
    process_next: bool,

    mesh: Handle<Mesh>,
    material: Handle<ColorMaterial>,

    cells: HashMap<IVec2, Entity>,
    counts: HashMap<IVec2, u8>,
    to_set: Vec<IVec2>,
    to_reset: Vec<IVec2>,
    to_despawn: Vec<Entity>,
}

impl CellsData {
    fn update(&mut self, commands: &mut Commands) {
        if !self.running && !self.process_next {
            return;
        }

        for (p, _) in self.cells.iter() {
            let c = self.counts.get(p).unwrap_or(&0);
            if c == &0 || c < &2 || c > &3 {
                self.to_reset.push(p.clone());
            }
        }

        for (p, n) in self.counts.iter() {
            if n == &3 && !self.cells.contains_key(p) {
                self.to_set.push(p.clone());
            }
        }

        // Apply buffers
        while let Some(c) = self.to_reset.pop() {
            self.remove(c)
        }

        while let Some(c) = self.to_set.pop() {
            self.add(c, commands);
        }

        self.to_set.clear();
        self.to_reset.clear();
        self.process_next = false;
    }

    fn increase(&mut self, p: IVec2) {
        let c = self.counts.get(&p).unwrap_or(&0);
        self.counts.insert(p, c + 1);
    }

    fn decrease(&mut self, p: IVec2) {
        let c = self.counts.get(&p).unwrap();

        if *c != 0 {
            self.counts.insert(p, c - 1);
        } else {
            self.counts.remove(&p);
        }
    }

    fn add(&mut self, c: IVec2, commands: &mut Commands) {
        let entity = commands
            .spawn((
                Mesh2d(self.mesh.clone()),
                MeshMaterial2d(self.material.clone()),
                Transform::from_xyz(CELL_SIZE * c.x as f32, CELL_SIZE * c.y as f32, 0.0)
                    .with_scale(Vec3::splat(CELL_SCALE)),
            ))
            .id();

        for nc in NEIGHBOURS.iter() {
            self.increase(c + nc);
        }

        self.cells.insert(c, entity);
    }

    fn remove(&mut self, c: IVec2) {
        for nc in NEIGHBOURS.iter() {
            self.decrease(c + nc);
        }

        self.to_despawn.push(self.cells.remove(&c).unwrap())
    }

    fn despawn_all(&mut self, commands: &mut Commands) {
        while let Some(entity) = self.to_despawn.pop() {
            commands.entity(entity).despawn();
        }
    }
}

pub const CONTROLS_TEXT: &'static str = r#"Controls:
WASD and mouse wheel.
Space - start/stop simulation.
"C" - clear field.
"F" - fill 200x200 cells.
"-" & "+" change simulation speed
Enter - process one tick
F11 - change fullscreen mode
"#;

fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    mut materials: ResMut<Assets<ColorMaterial>>,
) {
    commands.spawn((
        Camera2d {},
        Tonemapping::BlenderFilmic,
        Bloom {
            intensity: 0.6,
            ..Bloom::NATURAL
        },
    ));

    commands.insert_resource(ClearColor(CLEAR_COLOR));
    commands.insert_resource(Time::<Fixed>::from_seconds(TICK));
    commands.insert_resource(CellsData {
        time_scale: 1.0,
        process_next: false,
        running: false,
        mesh: meshes.add(Rectangle::new(CELL_SIZE, CELL_SIZE)),
        material: materials.add(CELL_COLOR),

        cells: HashMap::new(),
        counts: HashMap::new(),
        to_set: Vec::with_capacity(1024),
        to_reset: Vec::with_capacity(1024),
        to_despawn: Vec::with_capacity(1024),
    });

    commands.spawn((
        Node {
            margin: UiRect::all(Val::Px(12.0)),
            position_type: PositionType::Absolute,
            top: Val::Px(5.0),
            left: Val::Px(5.0),
            ..default()
        },
        TextColor(Color::srgb(0.0, 0.5, 0.0)),
        Text::new(CONTROLS_TEXT),
        TextFont {
            font_size: 10.0,
            ..default()
        },
    ));

    commands.spawn((
        DebugText {},
        Node {
            margin: UiRect::all(Val::Px(12.0)),
            position_type: PositionType::Absolute,
            top: Val::Px(5.0),
            right: Val::Px(5.0),
            ..default()
        },
        TextColor(Color::srgb(0.0, 0.5, 0.0)),
        Text::default(),
        TextFont {
            font_size: 10.0,
            ..default()
        },
    ));
}

fn update(mut commands: Commands, mut cells_data: ResMut<CellsData>) {
    cells_data.update(&mut commands);
    cells_data.despawn_all(&mut commands);
}

fn global_mouse(window: &Window, camera: &Camera, transform: &GlobalTransform) -> Option<Vec2> {
    let position = window.cursor_position()?;
    let cursor = camera.viewport_to_world_2d(&transform, position).ok()?;

    Some(cursor)
}

fn global_cell(pos: Vec2) -> IVec2 {
    (pos.sub(CELL_SIZE / 2.0) / CELL_SIZE).ceil().as_ivec2()
}

fn left_click(
    mut commands: Commands,
    camera: Single<(Ref<Camera>, Ref<GlobalTransform>)>,
    window: Single<Ref<Window>, With<PrimaryWindow>>,
    mut cells_data: ResMut<CellsData>,
) {
    let (camera, transform) = camera.into_inner();
    let Some(global_mouse) = global_mouse(&window, &camera, &transform) else {
        return;
    };
    let global = global_cell(global_mouse);

    if cells_data.cells.contains_key(&global) {
        cells_data.remove(global);
        cells_data.despawn_all(&mut commands);
    } else {
        cells_data.add(global, &mut commands);
    }
}

fn space_pressed(mut cells_data: ResMut<CellsData>) {
    cells_data.running = !cells_data.running;
}

fn scale_time(
    mut commands: Commands,
    mut cells_data: ResMut<CellsData>,
    buttons: Res<ButtonInput<KeyCode>>,
) {
    let mut updated = false;

    if buttons.just_pressed(KeyCode::Minus) {
        cells_data.time_scale /= 2.0;
        updated = true;
    }

    if buttons.just_pressed(KeyCode::Equal) {
        cells_data.time_scale *= 2.0;
        updated = true;
    }

    if !updated {
        return;
    }
    cells_data.time_scale = cells_data.time_scale.clamp(1.0 / TIME_SCALE, TIME_SCALE);

    commands.insert_resource(Time::<Fixed>::from_seconds(TICK / cells_data.time_scale));
}

fn camera_controls(
    mut commands: Commands,
    camera: Single<
        (
            Mut<Transform>,
            Ref<GlobalTransform>,
            Ref<Camera>,
            Mut<Projection>,
        ),
        With<Camera2d>,
    >,
    mouse_buttons: Res<ButtonInput<MouseButton>>,
    wheel_input: Res<AccumulatedMouseScroll>,
    buttons: Res<ButtonInput<KeyCode>>,
    time: Res<Time>,

    // Pan camera data
    window: Single<(Entity, Mut<Window>), With<PrimaryWindow>>,
    mut last_pos: Local<Option<Vec2>>,
) {
    let (mut transform, global, camera, mut projection) = camera.into_inner();
    let (window_entity, mut window) = window.into_inner();

    let Some(current) = window.cursor_position() else {
        return;
    };

    let global_pos = camera.viewport_to_world_2d(&global, current).unwrap();
    let pos_delta = current - last_pos.unwrap_or(current);
    let viewport_size = camera.logical_viewport_size().unwrap();
    let proj_area = proj_area(&projection);
    let mouse_delta = pos_delta * proj_area / viewport_size;

    let current_scale = camera_scale(&projection);
    let mut speed = CAMERA_SPEED * current_scale;
    if buttons.pressed(KeyCode::ControlLeft) {
        speed *= 2.0;
    }

    let mut velocity = Vec3::ZERO;
    if buttons.pressed(KeyCode::KeyW) {
        velocity.y += 1.0;
    }
    if buttons.pressed(KeyCode::KeyA) {
        velocity.x -= 1.0;
    }
    if buttons.pressed(KeyCode::KeyS) {
        velocity.y -= 1.0;
    }
    if buttons.pressed(KeyCode::KeyD) {
        velocity.x += 1.0;
    }

    // Zoom movement
    let dy = wheel_input.delta.y;

    if dy != 0.0 {
        let zoom = match dy < 0.0 {
            true => -dy * 2.0,
            false => 1.0 / (dy * 2.0),
        };

        let prev_scale = current_scale;
        let new_scale = (prev_scale * zoom).clamp(1.0 / VIEW_SCALE, VIEW_SCALE);

        if prev_scale != new_scale {
            set_camera_scale(&mut projection, new_scale);
            transform.translation = Vec3::from((global_pos, 0.0));

            let middle = Vec2::new(window.width() / 2.0, window.height() / 2.0);
            window.set_cursor_position(Some(middle));
        }
    }

    // Delta from all movements
    let keyboard_delta = time.delta_secs() * velocity.normalize_or_zero() * speed;
    let delta = Vec3::new(mouse_delta.x, -mouse_delta.y, 0.0) - keyboard_delta;

    transform.translation = transform.translation - delta;

    if mouse_buttons.any_pressed([MouseButton::Middle, MouseButton::Right]) {
        *last_pos = Some(current);

        commands
            .entity(window_entity)
            .insert(CursorIcon::System(SystemCursorIcon::Grabbing));
    } else {
        *last_pos = None;

        commands
            .entity(window_entity)
            .insert(CursorIcon::System(SystemCursorIcon::Default));
    }
}

fn set_camera_scale(projection: &mut Projection, scale: f32) {
    match *projection {
        Projection::Orthographic(ref mut ort) => ort.scale = scale,
        _ => (),
    }
}

fn camera_scale(projection: &Projection) -> f32 {
    match *projection {
        Projection::Orthographic(ref ort) => ort.scale,
        _ => 1.0,
    }
}

fn proj_area(projection: &Projection) -> Vec2 {
    match *projection {
        Projection::Orthographic(ref ort) => ort.area.size(),
        _ => Vec2::ZERO,
    }
}

fn fill_space(mut commands: Commands, mut cells_data: ResMut<CellsData>) {
    for x in -100..100 {
        for y in -100..100 {
            let pos = IVec2::new(x, y);
            if !cells_data.cells.contains_key(&pos) {
                cells_data.add(pos, &mut commands);
            }
        }
    }
}

fn clear_cells(mut cells_data: ResMut<CellsData>, mut commands: Commands) {
    for e in cells_data.cells.values() {
        commands.entity(*e).despawn();
    }

    cells_data.cells.clear();
    cells_data.counts.clear();
}

fn add_tick(mut cells_data: ResMut<CellsData>) {
    cells_data.process_next = true;
}

fn switch_fullscreen(mut window: Single<Mut<Window>, With<PrimaryWindow>>) {
    window.mode = match window.mode {
        WindowMode::Windowed => WindowMode::BorderlessFullscreen(MonitorSelection::Current),
        _ => WindowMode::Windowed,
    };
}

#[derive(Component)]
pub struct DebugText;

fn update_debug(
    camera: Single<(Ref<Camera>, Ref<GlobalTransform>, Ref<Projection>)>,
    window: Single<Ref<Window>, With<PrimaryWindow>>,
    mut text: Single<Mut<Text>, With<DebugText>>,
    mut latest_mouse: Local<Option<IVec2>>,
    diagnostics: Res<DiagnosticsStore>,
    cells_data: Res<CellsData>,
) {
    let Some(fps_diagnostic) = diagnostics.get(&FrameTimeDiagnosticsPlugin::FPS) else {
        return;
    };

    let Some(fps) = fps_diagnostic.average().and_then(|v| Some(v as u32)) else {
        return;
    };

    let cells = cells_data.cells.len();

    if let Some(global_mouse) = global_mouse(&window, &camera.0, &camera.1) {
        let global = global_cell(global_mouse);
        *latest_mouse = Some(global);
    }

    let scale = 1.0 / camera_scale(&camera.2);

    let ct = global_cell(camera.1.translation().xy());
    let c_pos = format!("{} {}", ct.x, ct.y);
    let mouse = match *latest_mouse {
        Some(v) => format!("{} {}", v.x, v.y),
        None => String::from("None"),
    };

    let freq = TICK * cells_data.time_scale;

    text.0 = format!(
        "Debug:\nFPS: {}\nCells: {}\nPosition: {}\nMouse: {}\nScale: x{}\nFrequency: {}/sec\n",
        fps, cells, c_pos, mouse, scale, freq
    );
}

fn main() {
    App::new()
        .add_plugins((
            DefaultPlugins,
            FrameTimeDiagnosticsPlugin {
                max_history_length: 8,
                ..default()
            },
        ))
        .add_systems(PostStartup, setup)
        .add_systems(FixedUpdate, update)
        .add_systems(
            Update,
            (
                switch_fullscreen.run_if(input_just_pressed(KeyCode::F11)),
                space_pressed.run_if(input_just_pressed(KeyCode::Space)),
                left_click.run_if(input_just_pressed(MouseButton::Left)),
                clear_cells.run_if(input_just_pressed(KeyCode::KeyC)),
                fill_space.run_if(input_just_pressed(KeyCode::KeyF)),
                add_tick.run_if(input_just_pressed(KeyCode::Enter)),
                scale_time,
                camera_controls,
                update_debug,
            ),
        )
        .run();
}
