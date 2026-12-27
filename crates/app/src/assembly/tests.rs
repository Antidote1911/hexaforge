use super::*;
use hexaforge_core::{Access, Document};

fn sample() -> Tab {
    Tab {
        doc: Document::from_bytes(
            include_bytes!("../../../../examples/instructions/somme.bin").to_vec(),
            Access::Resizable,
        ),
        ..Default::default()
    }
}
fn finish(s: &mut Session) -> io::Result<()> {
    s.result = Some(s.job.take().unwrap().join()?);
    Ok(())
}

#[test]
fn grid_addresses_selection_and_back_follow_a_single_listing() -> io::Result<()> {
    let mut t = sample();
    let mut tool = Tool::default();
    t.base.0 = 0x1000;
    tool.toggle(&t);
    let s = tool.session.as_mut().unwrap();
    finish(s)?;
    let listing = &s.result.as_ref().unwrap().page;
    assert_eq!(listing.rows.len(), 6);
    assert_eq!(listing.rows[4].destination, Some(0x1007));
    s.select(&mut t, 12);
    assert_eq!(t.cursor.selection(14), Some(11..13));
    s.jump(&mut t, 7, true);
    assert_eq!(t.cursor.selection(14), Some(7..9));
    let before = s.back.pop().unwrap();
    s.jump(&mut t, before, false);
    assert_eq!(t.cursor.selection(14), Some(11..13));
    t.cursor.go(4, false, 14);
    s.observe(&t);
    assert_eq!(s.reveal, Some(4));
    assert_eq!(s.result.as_ref().unwrap().page.index(4), Some(1));
    t.doc.replace(0..1, vec![0x90], "Essai")?;
    assert!(!s.matches(&t));
    tool.toggle(&t);
    assert!(tool.session.is_none());
    Ok(())
}

#[test]
fn result_selection_never_shrinks_the_decoded_range() -> io::Result<()> {
    let mut t = sample();
    t.cursor.select(2..11);
    let mut tool = Tool::default();
    tool.toggle(&t);
    let s = tool.session.as_mut().unwrap();
    finish(s)?;
    assert_eq!(s.plan.range, 2..11);
    s.select(&mut t, 9);
    s.observe(&t);
    assert_eq!(t.cursor.selection(14), Some(9..11));
    assert_eq!(s.plan.range, 2..11);
    Ok(())
}

#[test]
fn paging_reconstructs_variable_width_boundaries_and_allows_cancellation() -> io::Result<()> {
    let data = [0x89, 0xd8].repeat(9000);
    let source = Snapshot::bytes(data);
    let tool = Tool {
        image: "0".into(),
        load: "0x4000".into(),
        ..Default::default()
    };
    let plan = tool.plan(0..source.len())?;
    let result = locate(
        source.clone(),
        plan.clone(),
        VecDeque::new(),
        12999,
        &mut |_, _| true,
    )?;
    let page = &result.page;
    assert_eq!(page.rows[page.index(12999).unwrap()].range, 12998..13000);
    let before = locate(
        source.clone(),
        plan.clone(),
        result.starts,
        4095,
        &mut |_, _| true,
    )?;
    assert_eq!(before.page.range, 0..4096);
    let canceled = locate(source, plan, VecDeque::new(), 12999, &mut |done, _| {
        done < 1
    });
    assert_eq!(canceled.err().unwrap().kind(), io::ErrorKind::Interrupted);
    Ok(())
}
