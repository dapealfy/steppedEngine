use std::fmt;
use std::ops::RangeInclusive;

use crate::{Layer, LayerId, Scene, Setting, Sun};

/// One change to a scene. Buttons, brush strokes and AI requests all become commands.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    SetSun(Sun),
    /// Inserts a layer, counting positions from the bottom. Without a position
    /// it goes on top. The scene chooses the ID.
    AddLayer {
        layer: Layer,
        position: Option<usize>,
    },
    /// Replaces the layer that has the same ID.
    SetLayer(Layer),
    /// Moves a layer to a position, counted from the bottom.
    MoveLayer {
        id: LayerId,
        position: usize,
    },
    RemoveLayer(LayerId),
}

/// What a command did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    /// The layer that was added or changed.
    pub layer: Option<LayerId>,
}

impl Command {
    fn run(self, scene: &mut Scene) -> Result<Outcome, CommandError> {
        let layer = match self {
            Self::SetSun(sun) => {
                check("sun azimuth", sun.azimuth, 0.0..=360.0)?;
                check("sun elevation", sun.elevation, 0.0..=90.0)?;
                scene.sun = sun;
                None
            }
            Self::AddLayer {
                mut layer,
                position,
            } => {
                check_layer(&mut layer)?;
                if scene.layers.len() >= Scene::MAX_LAYERS {
                    return Err(CommandError::TooManyLayers);
                }
                scene.last_layer += 1;
                layer.id = LayerId(scene.last_layer);
                let top = scene.layers.len();
                let id = layer.id;
                scene.layers.insert(position.unwrap_or(top).min(top), layer);
                Some(id)
            }
            Self::SetLayer(mut layer) => {
                check_layer(&mut layer)?;
                let index = find(scene, layer.id)?;
                let id = layer.id;
                scene.layers[index] = layer;
                Some(id)
            }
            Self::MoveLayer { id, position } => {
                let layer = scene.layers.remove(find(scene, id)?);
                scene.layers.insert(position.min(scene.layers.len()), layer);
                Some(id)
            }
            Self::RemoveLayer(id) => {
                scene.layers.remove(find(scene, id)?);
                None
            }
        };
        Ok(Outcome { layer })
    }
}

/// Why a command was refused. The scene is unchanged.
#[derive(Clone, Debug, PartialEq)]
pub enum CommandError {
    OutOfRange {
        what: String,
        value: f32,
        limits: RangeInclusive<f32>,
    },
    NoSuchLayer(LayerId),
    TooManyLayers,
    TooManyRules {
        layer: String,
    },
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutOfRange {
                what,
                value,
                limits,
            } => write!(
                f,
                "{what} is {value}, but must be from {} to {}",
                limits.start(),
                limits.end()
            ),
            Self::NoSuchLayer(LayerId(id)) => write!(f, "there is no layer {id}"),
            Self::TooManyLayers => write!(f, "a scene holds {} layers", Scene::MAX_LAYERS),
            Self::TooManyRules { layer } => {
                write!(f, "{layer}: a mask holds {} rules", Layer::MAX_RULES)
            }
        }
    }
}

impl std::error::Error for CommandError {}

fn find(scene: &Scene, id: LayerId) -> Result<usize, CommandError> {
    scene
        .layers
        .iter()
        .position(|layer| layer.id == id)
        .ok_or(CommandError::NoSuchLayer(id))
}

fn check(
    what: impl Into<String>,
    value: f32,
    limits: RangeInclusive<f32>,
) -> Result<(), CommandError> {
    // NaN fails this too, because it is inside no range.
    if limits.contains(&value) {
        Ok(())
    } else {
        Err(CommandError::OutOfRange {
            what: what.into(),
            value,
            limits,
        })
    }
}

fn check_layer(layer: &mut Layer) -> Result<(), CommandError> {
    let Layer {
        name,
        strength,
        kind,
        mask,
        ..
    } = layer;
    if mask.len() > Layer::MAX_RULES {
        return Err(CommandError::TooManyRules {
            layer: name.clone(),
        });
    }
    let check_setting = |Setting {
                             name: setting,
                             value,
                             limits,
                             ..
                         }: Setting<'_>| {
        check(
            format!("{name}: {}", setting.to_lowercase()),
            *value,
            limits,
        )
    };
    check(format!("{name}: strength"), *strength, 0.0..=1.0)?;
    for (point, at) in kind.points() {
        for value in at.to_array() {
            let what = format!("{name}: {}", point.to_lowercase());
            check(what, value, -Scene::REACH..=Scene::REACH)?;
        }
    }
    kind.settings().into_iter().try_for_each(check_setting)?;
    for rule in mask {
        rule.settings().into_iter().try_for_each(check_setting)?;
    }
    Ok(())
}

/// Owns the scene. Others can read it, but only [`Document::apply`] can change it.
#[derive(Default)]
pub struct Document {
    scene: Scene,
}

impl Document {
    pub fn new(scene: Scene) -> Self {
        Self { scene }
    }

    pub fn scene(&self) -> &Scene {
        &self.scene
    }

    /// Runs a command completely or not at all.
    pub fn apply(&mut self, command: Command) -> Result<Outcome, CommandError> {
        let mut next = self.scene.clone();
        let outcome = command.run(&mut next)?;
        self.scene = next;
        Ok(outcome)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Crater, LayerKind, MaskBy, MaskRule, Mountain, Smoothing, Terraces};

    fn mountain() -> Layer {
        Layer::new(LayerKind::Mountain(Mountain::default()))
    }

    fn add(document: &mut Document, kind: LayerKind, position: Option<usize>) -> LayerId {
        let layer = Layer::new(kind);
        let outcome = document.apply(Command::AddLayer { layer, position });
        outcome.unwrap().layer.unwrap()
    }

    fn order(document: &Document) -> Vec<LayerId> {
        document.scene().layers.iter().map(|l| l.id).collect()
    }

    #[test]
    fn a_command_changes_the_scene() {
        let mut document = Document::default();
        let sun = Sun {
            azimuth: 270.0,
            elevation: 12.0,
        };
        document.apply(Command::SetSun(sun)).unwrap();
        assert_eq!(document.scene().sun, sun);
    }

    #[test]
    fn layers_can_be_added_moved_changed_and_removed() {
        let mut document = Document::default();
        let a = add(
            &mut document,
            LayerKind::Mountain(Mountain::default()),
            None,
        );
        let b = add(&mut document, LayerKind::Crater(Crater::default()), None);
        let c = add(
            &mut document,
            LayerKind::Terraces(Terraces::default()),
            Some(0),
        );
        assert_eq!(order(&document), [c, a, b]);

        document
            .apply(Command::MoveLayer { id: c, position: 2 })
            .unwrap();
        assert_eq!(order(&document), [a, b, c]);

        let mut changed = document.scene().layers[1].clone();
        changed.name = "Old volcano".into();
        document.apply(Command::SetLayer(changed)).unwrap();
        assert_eq!(document.scene().layers[1].name, "Old volcano");

        document.apply(Command::RemoveLayer(a)).unwrap();
        assert_eq!(order(&document), [b, c]);
        // An ID is never used twice, so nothing can mistake one layer for another.
        let d = add(
            &mut document,
            LayerKind::Smoothing(Smoothing::default()),
            None,
        );
        assert!(![a, b, c].contains(&d));
    }

    #[test]
    fn a_refused_command_changes_nothing() {
        let mut document = Document::default();
        add(
            &mut document,
            LayerKind::Mountain(Mountain::default()),
            None,
        );
        let before = document.scene().clone();

        let mut too_high = before.layers[0].clone();
        too_high.kind = LayerKind::Mountain(Mountain {
            height: 9000.0,
            ..Default::default()
        });
        let mut nowhere = mountain();
        nowhere.kind.points()[0].1.x = f32::NAN;
        let mut steep = mountain();
        steep.mask = vec![MaskRule {
            to: 120.0,
            ..MaskRule::new(MaskBy::Slope)
        }];
        let mut fussy = mountain();
        fussy.mask = vec![MaskRule::new(MaskBy::Height); Layer::MAX_RULES + 1];
        let mut stranger = mountain();
        stranger.id = LayerId(99);
        let add = |layer| Command::AddLayer {
            layer,
            position: None,
        };
        for command in [
            Command::SetSun(Sun {
                azimuth: f32::NAN,
                elevation: 45.0,
            }),
            Command::SetLayer(too_high),
            Command::SetLayer(stranger),
            Command::RemoveLayer(LayerId(99)),
            Command::MoveLayer {
                id: LayerId(99),
                position: 0,
            },
            add(nowhere),
            add(steep),
            add(fussy),
        ] {
            assert!(document.apply(command.clone()).is_err(), "{command:?}");
            assert_eq!(*document.scene(), before);
        }
    }

    #[test]
    fn errors_say_what_is_allowed() {
        let mut layer = mountain();
        layer.name = "Peak".into();
        layer.kind = LayerKind::Mountain(Mountain {
            height: 9000.0,
            ..Default::default()
        });
        let command = Command::AddLayer {
            layer,
            position: None,
        };
        let error = Document::default().apply(command).unwrap_err();
        assert_eq!(
            error.to_string(),
            "Peak: height is 9000, but must be from 5 to 2000"
        );
    }

    #[test]
    fn new_layers_start_within_their_limits() {
        for kind in LayerKind::examples() {
            let mut layer = Layer::new(kind);
            layer.mask = MaskBy::ALL.map(MaskRule::new).to_vec();
            check_layer(&mut layer).unwrap();
        }
    }
}
