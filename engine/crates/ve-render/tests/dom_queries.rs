//! The page APIs that read the rendered page: tree walkers, rendered text, the elements at a point, and matrices.
use std::path::Path;
use ve_render::PageRenderer;

fn ask(html: &str, code: &str) -> String {
    PageRenderer::from_html(html, Path::new("queries.html"), (1920, 1080)).unwrap().eval_json(code).unwrap()
}

#[test]
fn a_tree_walker_skips_a_node_and_rejects_a_subtree() {
    let html = r#"<!DOCTYPE html><html><body><main><p>a<b>b</b></p><i><u>c</u></i><p>d</p></main></body></html>"#;
    let walk = |filter: &str| {
        ask(
            html,
            &format!(
                "(() => {{ const w = document.createTreeWalker(document.querySelector('main'), NodeFilter.SHOW_ELEMENT, {filter}); const out = []; while (w.nextNode()) out.push(w.currentNode.localName); while (w.previousNode()) out.push(w.currentNode.localName); return out.join(' '); }})()"
            ),
        )
    };
    assert_eq!(walk("null"), "\"p b i u p u i b p main\"");
    assert_eq!(walk("(n) => n.localName === 'i' ? NodeFilter.FILTER_SKIP : NodeFilter.FILTER_ACCEPT"), "\"p b u p u b p main\"");
    assert_eq!(walk("{ acceptNode: (n) => n.localName === 'i' ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT }"), "\"p b p b p main\"");
    let text = "(() => { const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT); let s = ''; while (w.nextNode()) s += w.currentNode.data; return s.trim(); })()";
    assert_eq!(ask(html, text), "\"abcd\"");
    let moves = "(() => { const w = document.createTreeWalker(document.querySelector('main'), 1); return [w.firstChild(), w.nextSibling(), w.firstChild(), w.nextSibling(), w.parentNode(), w.nextSibling(), w.nextSibling()].map((n) => n && n.localName); })()";
    assert_eq!(ask(html, moves), r#"["p","i","u",null,"i","p",null]"#);
    let back = "(() => { const w = document.createNodeIterator(document.querySelector('main'), 1); const s = []; for (let n; (n = w.nextNode());) s.push(n.localName); for (let n; (n = w.previousNode());) s.push(n.localName); return s.join(' '); })()";
    assert_eq!(ask(html, back), "\"main p b i u p p u i b p main\"");
}

#[test]
fn inner_text_is_the_text_as_laid_out() {
    let html = r#"<!DOCTYPE html><html><head><style>.f{display:flex}.n{display:none}.v{visibility:hidden}.u{text-transform:uppercase}</style></head><body>
      <div id="a">  one   <b>two</b>
        three<br>four </div>
      <div id="b" class="f"><span>2.4</span><span>M</span></div>
      <div id="c">x<span class="n">no</span><span class="v">no</span><span class="u">yes</span><script>let z;</script></div>
      <div id="d"><p>p1</p><p>p2</p><div>end</div></div>
      <div id="e" class="n">raw  text</div><pre id="g">a  b
c</pre></body></html>"#;
    let text = |id: &str| ask(html, &format!("document.getElementById('{id}').innerText"));
    assert_eq!(text("a"), r#""one two three\nfour""#);
    assert_eq!(text("b"), r#""2.4\nM""#);
    assert_eq!(text("c"), r#""xYES""#);
    assert_eq!(text("d"), r#""p1\n\np2\n\nend""#);
    assert_eq!(text("e"), r#""raw  text""#);
    assert_eq!(text("g"), r#""a  b\nc""#);
    assert_eq!(ask(html, "(() => { const e = document.getElementById('a'); e.innerText = 'x\\ny'; return e.innerHTML; })()"), r#""x<br>y""#);
}

#[test]
fn the_elements_at_a_point_come_top_first_and_a_turned_box_is_hit_by_its_own_corners() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0}div{position:absolute;left:0;top:0;width:200px;height:200px}
      #low{z-index:-1}#high{z-index:2}#flow{position:static}#off{pointer-events:none}#gone{visibility:hidden}
      #turn{left:400px;top:400px;width:100px;height:100px;rotate:45deg}#clip{left:800px;width:50px;height:50px;overflow:hidden}#wide{width:300px}</style></head>
      <body><div id="high"></div><div id="flow"></div><div id="plain"></div><div id="low"></div><div id="off"></div><div id="gone"></div><div id="turn"></div><div id="clip"><div id="wide"></div></div></body></html>"#;
    let at = |x: u32, y: u32| ask(html, &format!("document.elementsFromPoint({x}, {y}).map((e) => e.id || e.localName).join(' ')"));
    assert_eq!(at(100, 100), "\"high plain flow body low html\"");
    assert_eq!(at(450, 390), "\"turn html\"");
    assert_eq!(at(405, 405), "\"html\"");
    assert_eq!(at(820, 20), "\"wide clip body html\"");
    assert_eq!(at(900, 20), "\"body html\"");
    assert_eq!(ask(html, "document.elementFromPoint(-1, 5)"), "null");
}

#[test]
fn check_visibility_reads_display_and_what_it_is_asked_for() {
    let html = r#"<!DOCTYPE html><html><body><div style="display:none"><i></i></div><div style="opacity:0"><b></b></div><u style="visibility:hidden"></u></body></html>"#;
    let got = ask(
        html,
        "[document.querySelector('i').checkVisibility(), document.querySelector('b').checkVisibility(), document.querySelector('b').checkVisibility({ opacityProperty: true }), document.querySelector('u').checkVisibility(), document.querySelector('u').checkVisibility({ visibilityProperty: true })]",
    );
    assert_eq!(got, "[false,true,false,true,false]");
}

#[test]
fn a_dom_matrix_composes_inverts_and_prints() {
    let html = "<!DOCTYPE html><html><body></body></html>";
    let is = |code: &str, want: &str| assert_eq!(ask(html, code), want, "{code}");
    is("new DOMMatrix().translate(10, 20).scale(2).toString()", r#""matrix(2, 0, 0, 2, 10, 20)""#);
    is("new DOMMatrix('translate(10px, 20px) scale(2, 3)').toString()", r#""matrix(2, 0, 0, 3, 10, 20)""#);
    is("new DOMMatrix([1, 2, 3, 4, 5, 6]).multiply(new DOMMatrix([6, 5, 4, 3, 2, 1])).toString()", r#""matrix(21, 32, 13, 20, 10, 14)""#);
    is("new DOMMatrix([2, 0, 0, 4, 10, 20]).inverse().toString()", r#""matrix(0.5, 0, 0, 0.25, -5, -5)""#);
    is(
        "(() => { const p = new DOMMatrix().rotate(90).transformPoint(new DOMPoint(1, 0)); return [p.x, p.y, p.z, p.w].map((v) => Math.round(v * 1e6) / 1e6); })()",
        "[0,1,0,1]",
    );
    is(
        "(() => { const p = new DOMMatrix('rotateY(90deg)').transformPoint({ x: 1 }); return [p.x, p.y, p.z].map((v) => Math.round(v * 1e6) / 1e6 + 0); })()",
        "[0,0,-1]",
    );
    is(
        "[new DOMMatrix('rotateY(90deg)').is2D, new DOMMatrix('rotate(1turn)').is2D, new DOMMatrix().isIdentity, new DOMMatrix([0, 0, 0, 0, 0, 0]).inverse().is2D]",
        "[false,true,true,false]",
    );
    is("new DOMMatrix('perspective(100px)').m34", "-0.01");
    is(
        "['spin(3deg)', 'translate(3)', 'scale(1', 'rotate(10%)'].map((s) => { try { new DOMMatrix(s); return 'ok'; } catch (e) { return e.name; } })",
        r#"["SyntaxError","SyntaxError","SyntaxError","SyntaxError"]"#,
    );
}

#[test]
fn a_range_covers_only_the_letters_between_its_ends() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0;font:40px monospace}p{margin:0;width:max-content}#two{width:130px}#up{text-transform:uppercase}</style></head>
      <body><p id="one">abcde</p><p id="two">abcd efgh</p><p id="gap">  a   b </p><p id="mix">ab<b id="b">cd</b>ef</p><p id="up">abc</p></body></html>"#;
    let with = |id: &str, code: &str| {
        ask(
            html,
            &format!(
                "(() => {{ const p = document.getElementById('{id}'), t = p.firstChild, r = document.createRange(); const cell = document.getElementById('one').getBoundingClientRect().width / 5; const n = (v) => Math.round(v / cell * 100) / 100; {code} }})()"
            ),
        )
    };
    let span = "const b = r.getBoundingClientRect(); return [n(b.left), n(b.width)];";
    assert_eq!(with("one", &format!("r.setStart(t, 1); r.setEnd(t, 3); {span}")), "[1,2]");
    assert_eq!(with("one", &format!("r.setStart(t, 5); r.setEnd(t, 5); {span}")), "[5,0]");
    assert_eq!(with("one", "r.setStart(t, 4); r.setEnd(t, 2); return [r.startOffset, r.endOffset, r.collapsed];"), "[2,2,true]");
    assert_eq!(with("one", "try { r.setStart(t, 6); } catch (e) { return e.name; }"), r#""IndexSizeError""#);
    let lines = "return [...r.getClientRects()].map((b) => [n(b.left), n(b.width)]);";
    assert_eq!(with("two", &format!("r.selectNodeContents(t); {lines}")), "[[0,4],[0,4]]");
    assert_eq!(with("two", &format!("r.setStart(t, 2); r.setEnd(t, 7); {lines}")), "[[2,2],[0,2]]");
    assert_eq!(with("gap", &format!("r.setStart(t, 6); r.setEnd(t, 7); {span}")), "[2,1]");
    assert_eq!(with("gap", &format!("r.setStart(t, 0); r.setEnd(t, 2); {span}")), "[0,0]");
    assert_eq!(with("up", &format!("r.setStart(t, 1); r.setEnd(t, 2); {span}")), "[1,1]");
    assert_eq!(with("mix", &format!("r.setStart(t, 1); r.setEnd(p.lastChild, 1); {span}")), "[1,4]");
    assert_eq!(with("mix", "r.setStart(t, 1); r.setEnd(p.lastChild, 1); return [r.toString(), r.commonAncestorContainer.id];"), r#"["bcde","mix"]"#);
    assert_eq!(with("mix", &format!("r.selectNode(document.getElementById('b')); {span}")), "[2,2]");
}

#[test]
fn a_range_follows_the_transform_of_its_element() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0;font:40px monospace}p{margin:0;width:max-content;transform-origin:0 0;transform:translateX(100px) scale(2)}</style></head><body><p>abcd</p></body></html>"#;
    let code = "(() => { const p = document.querySelector('p'), r = document.createRange(); r.setStart(p.firstChild, 1); r.setEnd(p.firstChild, 2); const b = r.getBoundingClientRect(), w = p.offsetWidth / 4; return [Math.round((b.left - 100) / w), Math.round(b.width / w)]; })()";
    assert_eq!(ask(html, code), "[2,2]");
}

#[test]
fn a_computed_transform_is_one_matrix_and_its_origin_is_in_pixels() {
    let html = r#"<!DOCTYPE html><html><head><style>div{position:absolute;width:200px;height:100px}
      #pct{transform:translate(-50%,10%) scale(2)}#deep{transform:translateZ(5px)}#turn{transform:rotateX(90deg)}#flat{transform:translateZ(0) rotate(90deg)}
      #at{transform-origin:left 25% 3px;perspective:10px;perspective-origin:75% 0}#gone{display:none}</style></head>
      <body><div id="pct"></div><div id="deep"></div><div id="turn"></div><div id="flat"></div><div id="at"></div><div id="gone"></div></body></html>"#;
    let read = |id: &str, name: &str| ask(html, &format!("getComputedStyle(document.getElementById('{id}')).{name}"));
    assert_eq!(read("pct", "transform"), "\"matrix(2, 0, 0, 2, -100, 10)\"");
    assert_eq!(read("deep", "transform"), "\"matrix3d(1, 0, 0, 0, 0, 1, 0, 0, 0, 0, 1, 0, 0, 0, 5, 1)\"");
    assert_eq!(ask(html, "new DOMMatrix(getComputedStyle(document.getElementById('turn')).transform).m23"), "1");
    assert!(read("flat", "transform").starts_with("\"matrix("));
    assert_eq!(read("at", "transform"), "\"none\"");
    assert_eq!(read("pct", "transformOrigin"), "\"100px 50px\"");
    assert_eq!(read("at", "transformOrigin"), "\"0px 25px 3px\"");
    assert_eq!(read("at", "perspectiveOrigin"), "\"150px 0px\"");
    assert_eq!(read("gone", "transformOrigin"), "\"50% 50%\"");
}

#[test]
fn a_computed_gradient_prints_each_colour_as_rgb() {
    let html = r#"<!DOCTYPE html><html><body><i style="color:#010203;background:radial-gradient(closest-side,rgba(61,107,255,.55),transparent,red,currentcolor)"></i></body></html>"#;
    let want = r#""radial-gradient(closest-side, rgba(61, 107, 255, 0.55), rgba(0, 0, 0, 0), rgb(255, 0, 0), rgb(1, 2, 3))""#;
    assert_eq!(ask(html, "getComputedStyle(document.querySelector('i')).backgroundImage"), want);
}

#[test]
fn the_keyframes_of_a_css_animation_are_computed_values() {
    let html = r#"<!DOCTYPE html><html><head><style>:root{--e:cubic-bezier(.2,0,0,1);--w:400px;--d:calc(var(--w) * .5)}
      @keyframes a{0%{animation-timing-function:var(--e)}100%{translate:var(--d) 0;opacity:.5}}
      i{animation:a 1s linear(0,.3 20%,1) both}</style></head><body><i></i></body></html>"#;
    let got = ask(html, "document.getAnimations().flatMap((a) => a.effect.getKeyframes()).map((k) => [k.offset, k.easing, k.translate, k.opacity])");
    assert_eq!(got, r#"[[0,"cubic-bezier(0.2, 0, 0, 1)","none","1"],[1,"linear(0 0%, 0.3 20%, 1 100%)","200px","0.5"]]"#);
}

#[test]
fn a_shape_inside_an_svg_has_its_own_box() {
    let html = r#"<!DOCTYPE html><html><body style="margin:0"><svg width="200" height="100" viewBox="0 0 100 50"><g transform="translate(10 5)"><rect id="r" width="20" height="10" fill="none"/></g></svg></body></html>"#;
    let got = ask(html, "(() => { const r = document.getElementById('r').getBoundingClientRect(); return [r.x, r.y, r.width, r.height].map(Math.round); })()");
    assert_eq!(got, "[20,10,40,20]");
}

#[test]
fn the_scroll_size_holds_what_overflows_and_the_client_size_leaves_the_border_out() {
    let html = r#"<!DOCTYPE html><html><head><style>body{margin:0}.b{position:relative;width:100px;height:50px;overflow:hidden;border:2px solid;margin-bottom:9px}
      i{position:absolute;left:80px;top:10px;width:60px;height:90px}</style></head><body>
      <div class="b" id="fits"><u style="display:block;width:40px;height:10px"></u></div>
      <div class="b" id="over"><i></i></div>
      <div class="b" id="moved"><i style="left:0;top:0;translate:70px 0"></i></div>
      <div class="b" id="inner"><div style="width:40px;height:40px;overflow:hidden"><p style="width:400px;height:400px"></p></div></div>
      <div class="b" id="text" style="white-space:nowrap;font-size:20px">this text is far too long for its box</div></body></html>"#;
    let sizes = |id: &str| {
        ask(
            html,
            &format!(
                "(() => {{ const e = document.getElementById('{id}'); return [e.offsetWidth, e.clientWidth, e.scrollWidth, e.scrollHeight, e.clientLeft]; }})()"
            ),
        )
    };
    assert_eq!(sizes("fits"), "[104,100,100,50,2]");
    assert_eq!(sizes("over"), "[104,100,140,100,2]");
    assert_eq!(sizes("moved"), "[104,100,130,90,2]");
    assert_eq!(sizes("inner"), "[104,100,100,50,2]");
    assert_eq!(ask(html, "document.getElementById('text').scrollWidth > 200"), "true");
}
