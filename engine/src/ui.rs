use crate::prelude::*;


#[derive(Component)]
pub(crate) struct GrassColorSlider;
#[derive(Component)]
pub(crate) struct GrassColorKnob;
#[derive(Component)]
pub(crate) struct GrassColorValue;

#[derive(Component)]
pub(crate) struct BigtreeColorSlider;
#[derive(Component)]
pub(crate) struct BigtreeColorKnob;

#[derive(Component)]
pub(crate) struct BigtreeColorValue;

#[derive(Component)]
pub(crate) struct SmalltreeColorSlider;
#[derive(Component)]
pub(crate) struct SmalltreeColorKnob;

#[derive(Component)]
pub(crate) struct SmalltreeColorValue;

#[derive(Component)]
pub(crate) struct ShrubColorSlider;
#[derive(Component)]
pub(crate) struct ShrubColorKnob;
#[derive(Component)]
pub(crate) struct ShrubColorValue;


#[derive(Component)]
pub(crate) struct ConiferColorSlider;
#[derive(Component)]
pub(crate) struct ConiferColorKnob;
#[derive(Component)]
pub(crate) struct ConiferColorValue;

#[derive(Component)]
pub(crate) struct ColVarSlider;
#[derive(Component)]
pub(crate) struct ColVarKnob;
#[derive(Component)]
pub(crate) struct ColVarValue;

#[derive(Component)]
pub(crate) struct SlidersUI;

pub(crate) fn setup_color_sliders_ui(
    mut commands: Commands
) {
    // grass
    let grass_color_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("grass color"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(50.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let grass_value_text = (
        SlidersUI,
        Visibility::Hidden,
        GrassColorValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(50.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let grass_color_container = (
        SlidersUI,
        Visibility::Hidden,
        GrassColorSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(grass_colormap(0.5)),
        Node {
            top: Val::Px(50.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let grass_color_knob = (
        SlidersUI,
        Visibility::Hidden,
        GrassColorKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(grass_color_text);
    commands.spawn(grass_value_text);
    commands.spawn((grass_color_container, children![grass_color_knob]));

    // bigtree
    let bigtree_color_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("bigtree color"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(100.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let bigtree_value_text = (
        SlidersUI,
        Visibility::Hidden,
        BigtreeColorValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(100.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let bigtree_color_container = (
        SlidersUI,
        Visibility::Hidden,
        BigtreeColorSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(leaf_colormap(0.5)),
        Node {
            top: Val::Px(100.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let bigtree_color_knob = (
        SlidersUI,
        Visibility::Hidden,
        BigtreeColorKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(bigtree_color_text);
    commands.spawn(bigtree_value_text);
    commands.spawn((bigtree_color_container, children![bigtree_color_knob]));
    
    // smalltree
    let smalltree_color_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("smalltree color"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(150.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let smalltree_value_text = (
        SlidersUI,
        Visibility::Hidden,
        SmalltreeColorValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(150.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let smalltree_color_container = (
        SlidersUI,
        Visibility::Hidden,
        SmalltreeColorSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(leaf_colormap(0.5)),
        Node {
            top: Val::Px(150.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let smalltree_color_knob = (
        SlidersUI,
        Visibility::Hidden,
        SmalltreeColorKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(smalltree_color_text);
    commands.spawn(smalltree_value_text);
    commands.spawn((smalltree_color_container, children![smalltree_color_knob]));
    
    // shrub
    let shrub_color_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("shrub color"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(200.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let shrub_value_text = (
        SlidersUI,
        Visibility::Hidden,
        ShrubColorValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(200.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let shrub_color_container = (
        SlidersUI,
        Visibility::Hidden,
        ShrubColorSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(leaf_colormap(0.5)),
        Node {
            top: Val::Px(200.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let shrub_color_knob = (
        SlidersUI,
        Visibility::Hidden,
        ShrubColorKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(shrub_color_text);
    commands.spawn(shrub_value_text);
    commands.spawn((shrub_color_container, children![shrub_color_knob]));
    
    // conifer
    let conifer_color_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("conifer color"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(250.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let conifer_value_text = (
        SlidersUI,
        Visibility::Hidden,
        ConiferColorValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(250.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let conifer_color_container = (
        SlidersUI,
        Visibility::Hidden,
        ConiferColorSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(conifer_colormap(0.5)),
        Node {
            top: Val::Px(250.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let conifer_color_knob = (
        SlidersUI,
        Visibility::Hidden,
        ConiferColorKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(conifer_color_text);
    commands.spawn(conifer_value_text);
    commands.spawn((conifer_color_container, children![conifer_color_knob]));
    
    // col_var
    let col_var_text = (
        SlidersUI,
        Visibility::Hidden,
        Text::new("col variance"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Left),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(300.0 + 0.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(150.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let col_var_value_text = (
        SlidersUI,
        Visibility::Hidden,
        ColVarValue,
        Text::new("0.50"),
        TextFont { font_size: 15.0, ..default() },
        TextLayout::new_with_justify(JustifyText::Right),
        TextColor(Color::BLACK),
        Node {
            top: Val::Px(300.0 + 0.0),
            left: Val::Px(10.0 + 150.0),
            height: Val::Px(20.0),
            width: Val::Px(50.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    let col_var_container = (
        SlidersUI,
        Visibility::Hidden,
        ColVarSlider,
        RelativeCursorPosition::default(),
        BackgroundColor(Color::srgb(0.5, 0.5, 0.5)),
        Node {
            top: Val::Px(300.0 + 20.0),
            left: Val::Px(10.0 + 0.0),
            height: Val::Px(20.0),
            width: Val::Px(200.0),
            position_type: PositionType::Absolute,
            justify_content: JustifyContent::FlexStart,
            ..default()
        },
    );
    let col_var_knob = (
        SlidersUI,
        Visibility::Hidden,
        ColVarKnob,
        BackgroundColor(Color::WHITE.into()),
        Node {
            top: Val::Px(0.0),
            left: Val::Px(100.0),
            height: Val::Px(20.0),
            width: Val::Px(20.0),
            position_type: PositionType::Absolute,
            ..default()
        },
    );
    commands.spawn(col_var_text);
    commands.spawn(col_var_value_text);
    commands.spawn((col_var_container, children![col_var_knob]));
}

#[derive(Resource)]
pub(crate) struct MeshMaterialTimer(pub(crate) Timer);

pub(crate) fn reassign_new_mesh_materials(
    mut commands: Commands,

    time: Res<Time>,
    mut timer: ResMut<MeshMaterialTimer>,

    standard_materials: ResMut<Assets<StandardMaterial>>,
    leaf_materials: ResMut<Assets<LeafMaterial>>,
    asset_server: Res<AssetServer>,

    plant_colors: ResMut<PlantColors>,

    camera_query: Query<&Transform, With<Camera3d>>,
    mesh_material_not_assigned_query: Query<(Entity, &Name, &MeshMaterial3d<StandardMaterial>, &GlobalTransform, &Mesh3d), Without<NewMeshMaterialAssigned>>,
    mesh_materials_assigned_query: Query<Entity, With<NewMeshMaterialAssigned>>,
) {
    if !timer.0.tick(time.delta()).just_finished() {
        return;
    }

    for entity in mesh_materials_assigned_query.iter() {
        commands.entity(entity).remove::<NewMeshMaterialAssigned>();
    }

    assign_new_mesh_materials(
        commands,
        asset_server,
        standard_materials,
        leaf_materials,
        camera_query,
        mesh_material_not_assigned_query,
        plant_colors.into(),
    );
}

// #[derive(Resource)]
// struct ResMaterials {
//     grass_mesh_handle: Handle<Mesh>,
//     standar: Handle<StandardMaterial>,
//     grass_material_handle: Handle<StandardMaterial>,
// }

pub(crate) fn change_ground_color(
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    plant_colors: Res<PlantColors>,
    query: Query<&MeshMaterial3d<StandardMaterial>, With<ParcelGround>>,
) {
    for material_handle in &query {
        if let Some(material) = standard_materials.get_mut(&material_handle.0) {
            material.base_color = plant_colors.grass_color;
        }
    }
}

pub(crate) fn color_sliders_system(
    mut commands: Commands,
    mouse_buttons: Res<ButtonInput<MouseButton>>,

    mut sliders: ParamSet<(
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<GrassColorSlider>>,
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<BigtreeColorSlider>>,
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<SmalltreeColorSlider>>,
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<ShrubColorSlider>>,
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<ConiferColorSlider>>,
        Single<(&RelativeCursorPosition, &mut BackgroundColor), With<ColVarSlider>>,
    )>,

    mut knobs: ParamSet<(
        Single<&mut Node, With<GrassColorKnob>>,
        Single<&mut Node, With<BigtreeColorKnob>>,
        Single<&mut Node, With<SmalltreeColorKnob>>,
        Single<&mut Node, With<ShrubColorKnob>>,
        Single<&mut Node, With<ConiferColorKnob>>,
        Single<&mut Node, With<ColVarKnob>>,
    )>,

    mut values: ParamSet<(
        Single<&mut Text, With<GrassColorValue>>,
        Single<&mut Text, With<BigtreeColorValue>>,
        Single<&mut Text, With<SmalltreeColorValue>>,
        Single<&mut Text, With<ShrubColorValue>>,
        Single<&mut Text, With<ConiferColorValue>>,
        Single<&mut Text, With<ColVarValue>>,
    )>,

    grass_mega_mesh_query: Query<Entity, With<GrassMegaMesh>>,
    mut meshes: ResMut<Assets<Mesh>>,
    mut standard_materials: ResMut<Assets<StandardMaterial>>,
    leaf_materials: ResMut<Assets<LeafMaterial>>,
    asset_server: Res<AssetServer>,

    mut plant_colors: ResMut<PlantColors>,
    res_args: Res<ResArgs>,

    res_parcel_buildings_paths_plants: Res<ResParcelBuildingsPathsPlants>,

    camera_query: Query<&Transform, With<Camera3d>>,
    mesh_material_not_assigned_query: Query<(Entity, &Name, &MeshMaterial3d<StandardMaterial>, &GlobalTransform, &Mesh3d), Without<NewMeshMaterialAssigned>>,
    mesh_materials_assigned_query: Query<Entity, With<NewMeshMaterialAssigned>>,
) {
    // grass
    let (relative_cursor_position, mut slider_background) = sliders.p0().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p0().into_inner();
                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p0().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.grass_t = relative_cursor_position.x;
                plant_colors.grass_color = grass_colormap(relative_cursor_position.x);
                
                slider_background.0 = plant_colors.grass_color;

                for entity in grass_mega_mesh_query.iter() {
                    commands.entity(entity).despawn();
                }
                
                if (res_args.arg_what_to_do == "visualize"
                    || res_args.arg_what_to_do == "visualize-save"
                    || res_args.arg_what_to_do == "visualize-save-voxels")
                    && res_args.arg_spawn_grass
                {
                    spawn_grass_mega_mesh(
                        &mut commands,
                        &mut meshes,
                        &mut standard_materials,
                        asset_server,
                        plant_colors,
                        &res_args,
                        &res_parcel_buildings_paths_plants,
                    );
                }

                return;
            }
        }
    }

    // bigtree
    let (relative_cursor_position, mut slider_background) = sliders.p1().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p1().into_inner();

                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p1().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.bigtree_t = relative_cursor_position.x;
                plant_colors.bigtree_color = leaf_colormap(relative_cursor_position.x);
                
                slider_background.0 = plant_colors.bigtree_color;

                for entity in mesh_materials_assigned_query.iter() {
                    commands.entity(entity).remove::<NewMeshMaterialAssigned>();
                }

                assign_new_mesh_materials(
                    commands,
                    asset_server,
                    standard_materials,
                    leaf_materials,
                    camera_query,
                    mesh_material_not_assigned_query,
                    plant_colors.into(),
                );

                return;
            }
        }
    }

    // smalltree
    let (relative_cursor_position, mut slider_background) = sliders.p2().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p2().into_inner();

                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p2().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.smalltree_t = relative_cursor_position.x;
                plant_colors.smalltree_color = leaf_colormap(relative_cursor_position.x);
                
                slider_background.0 = plant_colors.smalltree_color;

                for entity in mesh_materials_assigned_query.iter() {
                    commands.entity(entity).remove::<NewMeshMaterialAssigned>();
                }

                assign_new_mesh_materials(
                    commands,
                    asset_server,
                    standard_materials,
                    leaf_materials,
                    camera_query,
                    mesh_material_not_assigned_query,
                    plant_colors.into(),
                );

                return;
            }
        }
    }

    // shrub
    let (relative_cursor_position, mut slider_background) = sliders.p3().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p3().into_inner();

                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p3().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.shrub_t = relative_cursor_position.x;
                plant_colors.shrub_color = leaf_colormap(relative_cursor_position.x);
                
                slider_background.0 = plant_colors.shrub_color;

                for entity in mesh_materials_assigned_query.iter() {
                    commands.entity(entity).remove::<NewMeshMaterialAssigned>();
                }

                assign_new_mesh_materials(
                    commands,
                    asset_server,
                    standard_materials,
                    leaf_materials,
                    camera_query,
                    mesh_material_not_assigned_query,
                    plant_colors.into(),
                );

                return;
            }
        }
    }

    // conifer
    let (relative_cursor_position, mut slider_background) = sliders.p4().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p4().into_inner();

                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p4().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.conifer_t = relative_cursor_position.x;
                plant_colors.conifer_color = conifer_colormap(relative_cursor_position.x);
                
                slider_background.0 = plant_colors.conifer_color;

                for entity in mesh_materials_assigned_query.iter() {
                    commands.entity(entity).remove::<NewMeshMaterialAssigned>();
                }

                assign_new_mesh_materials(
                    commands,
                    asset_server,
                    standard_materials,
                    leaf_materials,
                    camera_query,
                    mesh_material_not_assigned_query,
                    plant_colors.into(),
                );

                return;
            }
        }
    }

    // col_var
    let (relative_cursor_position, mut slider_background) = sliders.p5().into_inner();
    if let Some(relative_cursor_position) = relative_cursor_position.normalized {
        if mouse_buttons.just_pressed(MouseButton::Left) {
            if relative_cursor_position.x >= 0.0 && relative_cursor_position.x <= 1.0 &&
            relative_cursor_position.y >= 0.0 && relative_cursor_position.y <= 1.0 {
                let mut knob_node = knobs.p5().into_inner();

                knob_node.left = Val::Px(200.0 * relative_cursor_position.x);

                let mut value_text = values.p5().into_inner();
                value_text.0 = format!("{:.2}", relative_cursor_position.x);

                plant_colors.col_var_t = relative_cursor_position.x;
                
                slider_background.0 = Color::srgb(relative_cursor_position.x, relative_cursor_position.x, relative_cursor_position.x);

                for entity in mesh_materials_assigned_query.iter() {
                    commands.entity(entity).remove::<NewMeshMaterialAssigned>();
                }

                assign_new_mesh_materials(
                    commands,
                    asset_server,
                    standard_materials,
                    leaf_materials,
                    camera_query,
                    mesh_material_not_assigned_query,
                    plant_colors.into(),
                );

                return;
            }
        }
    }
}


pub(crate) fn toggle_fps_counter(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut fps_config: ResMut<FpsOverlayConfig>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyF) {
        fps_config.enabled = !fps_config.enabled;
    }
}

pub(crate) fn toggle_hud_text(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<&mut Visibility, With<HudText>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyP) {
        for mut visibility in query.iter_mut() {
            visibility.toggle_visible_hidden();
        }
    }
}

pub(crate) fn toggle_color_sliders(
    keyboard_input: Res<ButtonInput<KeyCode>>,
    mut query: Query<&mut Visibility, With<SlidersUI>>,
) {
    if keyboard_input.just_pressed(KeyCode::KeyS) {
        for mut visibility in query.iter_mut() {
            visibility.toggle_visible_hidden();
        }
    }
}
