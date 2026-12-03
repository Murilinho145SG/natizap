use super::{Edge, GUTTER, LEAST_PANE, PaneId, PaneTree, Rect};

const AREA: Rect = Rect::sized(1600.0, 900.0);

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 0.5
}

fn rect_of(tree: &PaneTree, pane: PaneId) -> Rect {
    tree.tiles(AREA)
        .into_iter()
        .find(|tile| tile.pane == pane)
        .map_or(Rect::sized(0.0, 0.0), |tile| tile.rect)
}

#[test]
fn starts_as_one_pane_filling_the_area() {
    let tree = PaneTree::new();
    assert_eq!(tree.panes(), [PaneId(0)]);
    assert!(!tree.is_split());
    assert_eq!(rect_of(&tree, PaneId(0)), AREA);
    assert_eq!(tree.gutters(AREA), []);
}

#[test]
fn splits_a_pane_on_any_side_and_focuses_the_new_one() {
    let mut tree = PaneTree::new();
    let right = tree.split(PaneId(0), Edge::Right, AREA);
    assert_eq!(right, Some(PaneId(1)));
    assert_eq!(tree.focused(), PaneId(1));
    let below = tree.split(PaneId(1), Edge::Bottom, AREA);
    assert_eq!(below, Some(PaneId(2)));
    let left = tree.split(PaneId(0), Edge::Left, AREA);
    assert_eq!(left, Some(PaneId(3)));
    assert_eq!(tree.panes(), [PaneId(3), PaneId(0), PaneId(1), PaneId(2)]);

    // Three across now: the left half split in two, the right half whole.
    let room = AREA.width - 2.0 * GUTTER;
    let stacked = rect_of(&tree, PaneId(2));
    assert!(close(stacked.x, room / 2.0 + 2.0 * GUTTER));
    assert!(close(stacked.height, (AREA.height - GUTTER) / 2.0));
    assert!(close(rect_of(&tree, PaneId(3)).width, room / 4.0));
}

#[test]
fn refuses_a_split_leaving_a_pane_too_small() {
    let mut tree = PaneTree::new();
    let narrow = Rect::sized(2.0 * LEAST_PANE.0 + GUTTER - 1.0, 900.0);
    assert_eq!(tree.split(PaneId(0), Edge::Right, narrow), None);
    assert_eq!(tree.panes(), [PaneId(0)]);
    assert!(tree.split(PaneId(0), Edge::Bottom, narrow).is_some());
}

#[test]
fn holds_many_panes_like_an_editor() {
    let mut tree = PaneTree::new();
    // Each split off the last: once it holds no two, its row evens out.
    let mut last = PaneId(0);
    for _ in 0..3 {
        last = tree.split(last, Edge::Right, AREA).unwrap_or(last);
    }
    assert_eq!(tree.panes().len(), 4);
    assert_eq!(tree.split(last, Edge::Right, AREA), None);
    for pane in tree.panes() {
        let _ = tree.split(pane, Edge::Bottom, AREA);
    }
    assert_eq!(tree.panes().len(), 8);
    for tile in tree.tiles(AREA) {
        assert!(tile.rect.width >= LEAST_PANE.0 - 0.5);
        assert!(tile.rect.height >= LEAST_PANE.1 - 0.5);
    }
}

#[test]
fn closing_a_pane_gives_its_room_back_and_folds_the_split() {
    let mut tree = PaneTree::new();
    let _ = tree.split(PaneId(0), Edge::Right, AREA);
    let _ = tree.split(PaneId(1), Edge::Bottom, AREA);
    assert!(tree.close(PaneId(2)));
    assert_eq!(tree.focused(), PaneId(1));
    assert!(close(rect_of(&tree, PaneId(1)).height, AREA.height));
    assert!(tree.close(PaneId(1)));
    assert!(!tree.is_split());
    assert_eq!(rect_of(&tree, PaneId(0)), AREA);
    assert!(!tree.close(PaneId(0)));
}

#[test]
fn dragging_a_gutter_resizes_its_panes_within_their_least() {
    let mut tree = PaneTree::new();
    let _ = tree.split(PaneId(0), Edge::Right, AREA);
    let gutter = tree.gutters(AREA).remove(0);
    tree.drag_gutter(&gutter.id, 1000.0 + GUTTER / 2.0, AREA);
    assert!(close(rect_of(&tree, PaneId(0)).width, 1000.0));
    tree.drag_gutter(&gutter.id, 50.0, AREA);
    assert!(close(rect_of(&tree, PaneId(0)).width, LEAST_PANE.0));
    tree.drag_gutter(&gutter.id, AREA.width, AREA);
    assert!(close(rect_of(&tree, PaneId(1)).width, LEAST_PANE.0));
    tree.even(&gutter.id);
    assert!(close(
        rect_of(&tree, PaneId(0)).width,
        rect_of(&tree, PaneId(1)).width
    ));
}

#[test]
fn moves_and_swaps_panes() {
    let mut tree = PaneTree::new();
    let _ = tree.split(PaneId(0), Edge::Right, AREA);
    let _ = tree.split(PaneId(1), Edge::Right, AREA);
    assert!(tree.move_pane(PaneId(2), PaneId(0), Edge::Bottom, AREA));
    assert_eq!(tree.panes(), [PaneId(0), PaneId(2), PaneId(1)]);
    assert!(close(rect_of(&tree, PaneId(2)).x, 0.0));
    assert!(!tree.move_pane(PaneId(1), PaneId(1), Edge::Left, AREA));
    tree.swap(PaneId(0), PaneId(1));
    assert_eq!(tree.panes(), [PaneId(1), PaneId(2), PaneId(0)]);
}

#[test]
fn a_maximized_pane_fills_the_area_until_given_back() {
    let mut tree = PaneTree::new();
    let _ = tree.split(PaneId(0), Edge::Right, AREA);
    tree.toggle_maximized(PaneId(0));
    assert_eq!(tree.tiles(AREA).len(), 1);
    assert_eq!(rect_of(&tree, PaneId(0)), AREA);
    assert_eq!(tree.gutters(AREA), []);
    tree.toggle_maximized(PaneId(0));
    assert_eq!(tree.tiles(AREA).len(), 2);
}
