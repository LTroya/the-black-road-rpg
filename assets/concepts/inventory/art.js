// Cut to the actual painted bounds of each object. Square cells would clip the plumes and flasks.
const objectArt = new Map();
STUDY.atlas.forEach((names, i) => names.forEach((id, j) => {
  objectArt.set(id, {sheet: i + 1, index: j, glyph: objectArt.size});
}));
const imagePath = (file) => window.studyArt?.[file] || file;
const codex = "../../../crates/control-plane/resources/images/codex/";

function artwork(id, style, size = "100%") {
  const ref = objectArt.get(id);
  const dimensions = `--edge:${typeof size === "number" ? size + "px" : size}`;
  if (!ref) return `<span class="art" style="${dimensions}">${sign("bag")}</span>`;
  if (style === "b") {
    const [body, lines, dot, tone] = marks[ref.glyph];
    return `<span class="art glyph" style="${dimensions};--tint:${pigment[tone]}">
      <svg viewBox="0 0 32 32" fill="none" stroke-linejoin="round" stroke-linecap="round" aria-hidden="true">
        <path d="${body}" fill="var(--tint)" fill-opacity=".22" stroke="var(--tint)" stroke-width="2.1"/>
        <path d="${lines}" stroke="var(--tint)" stroke-width="1.75"/>
        <path d="${dot}" fill="var(--tint)" fill-rule="evenodd"/>
      </svg></span>`;
  }
  const key = (style === "c" ? "ink" : "icons") + ref.sheet;
  const {size: [width, height], rects} = STUDY.regions[key];
  const [x, y, w, h] = rects[ref.index];
  const scale = 100 / Math.max(w, h);
  return `<span class="art" style="${dimensions}" aria-hidden="true"><i style="
    width:${w * scale}%;height:${h * scale}%;
    background-image:url('${imagePath(`art/${key}.webp`)}');
    background-size:${width / w * 100}% ${height / h * 100}%;
    background-position:${x / (width - w) * 100}% ${y / (height - h) * 100}%"></i></span>`;
}

// Wayfinder. One path for the contour, one for cut lines, one for the brightest inlay.
// Same order as atlas.json. Family pigments are separate from rarity.
const pigment = {
  moss: "#bfe8a4", fire: "#ffaf79", sea: "#75e1de", metal: "#d4e1ff",
  gold: "#ffcf74", arc: "#d7b4ff", red: "#ff9190", ice: "#88caff", wood: "#e7c6a4",
};
const marks = [
  // The Ashen Road
  ["M3 26 12 16 11 10 18 4 25 3 29 8 26 16 20 21 15 20 6 29Z","M8 21 11 24M13 16 16 19M16 11 20 7","M18 14 23 8 25 12 21 16Z","moss"],
  ["M11 3Q16 10 21 3L28 7 30 14 24 16 23 26 16 30 9 26 8 16 2 14 4 7Z","M8 10 16 15 24 10M9 18 16 23 23 18M16 24V29","M13 10 16 7 19 10 16 13Z","moss"],
  ["M3 23 8 10Q10 4 17 3L24 8 29 24 22 22 16 29 10 22Z","M9 20Q8 14 16 10 24 14 23 20M16 23V27","M11 19Q11 15 16 12 21 15 21 19L16 23Z M20 9Q20 3 29 3 26 10 20 9Z","moss"],
  ["M4 4H15L14 19 19 23 17 28H3L2 23 6 17ZM19 6H29L26 18 30 23 29 27H22L20 20Z","M5 10H14M20 12H27M7 21 13 18M3 24H12","M5 5H14V8H5Z","moss"],
  ["M16 2A14 14 0 1 1 15.99 2Z","M16 6A10 10 0 1 1 15.99 6M15 6 9 23M23 10 17 26","M16 10 22 16 16 22 10 16Z","wood"],
  ["M4 15 11 6 24 4 29 15 25 24 16 29 7 26 3 22Z","M8 18Q11 29 22 20L22 16M5 15 15 19 25 12 24 4","M8 12 14 7 21 7 21 11 14 16 10 15Z","gold"],
  ["M4 13Q7 7 12 10L16 13 21 10Q27 9 28 16L25 22 16 30 6 21Z","M3 2 13 10M29 2 19 10M10 14 8 17 15 25","M16 17 21 13 24 16 16 26Z","moss"],
  ["M3 26 16 13 10 11 16 8 18 3Q30 6 29 19L25 25Q24 15 20 16L6 29Z","M14 11Q25 7 27 18M7 22 10 25M11 18 14 21","M15 15 19 10 21 13 18 17Z","fire"],
  // The Cinderwood
  ["M3 14 10 4 16 7 22 4 29 14 26 27 21 22 16 29 11 22 6 27Z","M5 14 12 11 16 15 20 11 27 14M11 22 10 16M21 22 22 16","M13 18 16 16 19 18 16 26Z","fire"],
  ["M5 4H16L14 21 19 26 17 29H4L5 19 1 14 7 15ZM19 5 28 4 26 20 30 25 29 28H21L18 19Z","M8 9 13 12M21 10 26 12M6 23H12","M3 9 9 12 10 19 5 16Z M17 13 23 16 23 21Z","fire"],
  ["M3 9 10 16 11 10 16 3 21 10 22 16 29 9 26 23 22 27H10L6 23Z","M7 21H25M16 4V13","M12 18 16 12 20 18 16 24Z","fire"],
  ["M3 9 12 13 16 11 20 13 29 9 27 18 23 22H20L16 28 12 22H9L5 18Z","M7 4 16 11 25 4M5 14 10 17M27 14 22 17","M11 17 13 14 16 16 19 14 21 17 16 24Z","fire"],
  ["M4 19Q8 4 22 5L28 2 25 10Q31 21 19 27 8 32 4 24Z","M8 19Q7 29 20 22L23 15M7 17 22 9M15 13 16 17 23 12","M8 12 14 6 22 5 17 11Z","fire"],
  // The temple
  ["M3 26 15 14Q26 17 24 9L16 8Q21 0 27 6 33 18 18 20L7 30Z","M9 20 13 25M13 16 17 21","M4 25 8 22 11 25 7 29Z","sea"],
  ["M11 3 16 7 21 3 29 10 26 15 22 13 26 28 16 30 6 28 10 13 6 15 3 10Z","M12 8 19 14 18 27M21 8 14 14 12 26M7 10H11M21 10H25","M13 17 16 13 19 17 16 20Z","sea"],
  ["M5 5 13 4 14 24Q13 30 7 29 3 28 4 21ZM19 3 26 4 29 21Q30 28 24 28 19 28 19 21Z","M5 11 13 17M13 11 5 17M19 10 27 16M26 10 19 16","M4 20H14V24H4Z M19 19H29V23H19Z","sea"],
  ["M3 26 6 19 7 10Q16 2 25 10L26 19 29 26 20 28 20 18 12 18 12 28Z","M13 7V4Q16 0 19 4V7M8 12H24M8 22H11M21 22H24","M8 14H24L21 17H11Z","sea"],
  ["M6 22 10 18 11 11Q16 7 21 11L22 18 26 22Z","M6 2 16 9 26 2M11 17H21","M13 24H19L16 30Z M14 10H18V15H14Z","gold"],
  ["M3 16 8 7 19 3 27 7 29 17 24 25 14 29 5 25Z","M9 15 16 19 25 13M7 17Q11 29 22 19M8 9 15 13","M10 9 19 5 25 9 20 14 16 16Z","sea"],
  // Adamantium and gold
  ["M9 19 21 5 30 2 27 12 14 23 9 29 4 27 3 24Z","M5 14 18 27M12 20 27 5","M5 13 10 14 19 23 19 28Z M3 24 8 25 8 30 2 30Z","metal"],
  ["M3 6 10 3 16 7 22 3 29 6 30 15 24 14 23 26 16 30 9 26 8 14 2 15Z","M4 10 10 8 13 11M28 10 22 8 19 11M8 17 16 22 24 17M9 22 16 27 23 22","M12 14 16 9 20 14 16 19Z","metal"],
  ["M4 27 5 15Q7 5 19 8L26 13 29 28 20 25 20 19 12 19 12 25Z","M6 14 16 17 26 14M16 12V22","M9 8Q19 -3 30 8L28 15 22 8 13 7Z M13 18H19L16 25Z","metal"],
  ["M3 5 9 3 15 5 14 19 18 25 17 28H3L5 18ZM18 5 23 3 29 5 26 18 30 25 29 28H21L18 17Z","M4 10 10 13 14 10M19 10 23 13 28 10M5 22H14M21 22H27","M6 6H13L10 10Z M20 6H27L23 10Z","metal"],
  ["M3 15 11 11 24 13 24 23 18 28H7L3 25ZM10 10Q10 2 20 3 31 4 29 13 26 19 17 17Z","M3 19Q10 24 21 19M3 23 9 25 17 24","M16 9 20 6 24 9 20 13Z","gold"],
  // The workshop
  ["M2 20 8 11 24 4 30 13 27 20 10 28 3 25Z","M4 20 13 21 28 13M13 21 10 28M8 11 14 19","M12 12 18 8 23 10 17 15Z","metal"],
  ["M3 19 10 7 14 12 26 2 29 16 22 26 6 30Z","M6 29 16 12 15 24 26 2M10 8 8 19M22 26 28 14","M10 25 14 17 13 23 20 19Z","arc"],
  ["M3 24 14 13 9 8 10 3 17 9 24 8 23 15 29 22 24 23 19 18 8 29Z","M6 21 11 26M10 17 15 22","M13 13 19 9 22 13 18 18Z","fire"],
  ["M4 27 8 14Q16 3 27 4L24 12 19 14 23 15 16 22 9 22Z","M3 29 21 10M17 26 23 23 30 28 20 29","M14 9 22 5 13 16Z","fire"],
  ["M3 24 6 14 22 3 28 5 29 12 12 28 5 28Z","M7 25 26 7M16 20 21 15M10 14 15 10","M8 18 11 13 15 14 12 19Z","ice"],
  ["M5 22 19 8 17 6 21 2 29 10 25 14 23 12 9 28Q1 31 5 22Z","M18 8 23 13M11 17 18 16","M6 23 11 18 15 19 8 27 6 26Z","metal"],
  ["M4 22 6 11 13 3 22 5 28 14 26 25 21 29 9 28Z","M17 18Q20 13 22 18 22 24 15 23 8 22 11 14 15 6 22 12","M7 19 10 23 9 25Z","arc"],
  ["M3 19 9 9 24 7 29 17 24 23 9 27 3 24Z","M4 19 10 22 28 15M7 15 17 12M11 26 14 22M17 13 23 5","M15 11Q14 2 29 2 28 10 15 11Z","wood"],
  ["M2 20 8 8 18 4 23 12 29 14 28 24 19 28 11 24 4 25Z","M2 20 13 17 18 4M13 17 11 24 23 12M18 20 28 15","M8 10 14 8 12 15 6 17Z","gold"],
  ["M4 15 10 9 16 2 22 9 28 15 24 24 16 30 8 24Z","M4 15 15 24 28 15M9 8 15 11 22 8","M16 10 22 16 16 22 10 16Z","moss"],
  // Belt and containers
  ["M12 9V4H20V9Q21 12 25 14 33 30 16 29 0 30 6 14Z","M9 10H23M8 18Q11 16 16 18T24 18","M8 20Q16 22 24 20 25 27 16 27 8 27 8 20Z","red"],
  ["M12 9 9 5 16 2 23 5 20 9 29 15 25 26 16 30 7 26 3 15Z","M9 10H23M3 15 7 19M25 19 29 15","M14 13H18V17H22V21H18V25H14V21H10V17H14Z","red"],
  ["M12 4H20V12L29 26 26 29H6L3 26 12 12Z","M10 8H22M11 17 21 17","M7 25 11 19H21L25 25Z","ice"],
  ["M10 13 11 7H20L21 12Q30 16 27 24 25 30 16 29 7 29 5 23 2 16 10 13Z","M9 11H22M7 24Q17 16 27 19","M14 8Q16 0 27 2 25 9 14 8Z M11 24 23 20Q20 29 11 24Z","moss"],
  ["M5 12Q5 7 9 7H23Q27 7 27 12L29 26Q24 30 16 29 8 30 3 26Z","M11 7V5Q16 0 21 5V7M5 14Q16 20 27 14M9 20V24H23V20","M13 14H19V20H13Z","wood"],
  ["M3 24V10L9 5H24L29 9V24L22 28H8Z","M3 15H29M9 6V24M23 6V24","M13 13H19V20H13Z","gold"],
];
// Reusable UI symbols, drawn for the review. All actionable marks get a text label.
function sign(name, size=20) {
  const paths = {
    road:"M3 20 10 4 13 11 16 6 22 20H15L13 16 9 20Z M10 4 10 14 5 20",
    bag:"M4 20V9Q4 6 8 6H16Q20 6 20 10V20Q12 23 4 20ZM9 6V4Q12 1 15 4V6M4 10Q12 14 20 10M12 11V15M8 17H16",
    bank:"M2 18V8L6 4H18L22 8V18L18 20H6ZM2 11H22M7 5V19M17 5V19M12 10V14",
    hero:"M4 19V10A8 8 0 0 1 20 10V19L15 22 14 14 17 11 12 12 7 11 10 14 9 22ZM12 4V9",
    forge:"M3 10H21L17 14H14V16L18 20H6L10 16V14H5ZM7 4H16V8H7ZM11 6V10",
    staff:"M12 2 14 9 21 12 14 14 12 22 9 14 2 12 9 9ZM17 3 21 7M21 3 17 7",
    items:"M3 3H10V10H3ZM14 3H21V10H14ZM3 14H10V21H3ZM14 14H21V21H14Z",
    down:"M6 9 12 15 18 9", left:"M15 5 8 12 15 19", right:"M9 5 16 12 9 19",
    arrow:"M3 12H21M14 5 21 12 14 19", back:"M21 12H3M10 5 3 12 10 19",
    close:"M5 5 19 19M19 5 5 19", plus:"M5 12H19M12 5V19", minus:"M5 12H19",
    check:"M3 12 9 18 21 5", more:"M4 7H20M4 12H16M4 17H12",
    lock:"M5 10H19V21H5ZM8 10V7A4 4 0 0 1 16 7V10M12 14V17",
    clock:"M21 12A9 9 0 1 1 3 12A9 9 0 1 1 21 12M12 7V12L16 14",
    star:"M12 1 14 9 22 12 14 15 12 23 10 15 2 12 10 9Z",
    compass:"M13 2 19 18 12 14 5 18ZM12 15V22M2 12H4M20 12H22",
    wing:"M3 5 20 8 14 11 8 11ZM6 12 17 14 11 16H8ZM9 17 15 18 12 20Z",
    leaf:"M3 21 16 8M6 18Q2 6 21 3 20 20 6 18ZM11 13V8M11 13 16 14",
    compare:"M4 4H10V20H4ZM14 4H20V20H14Z", expand:"M3 9V3H9M21 9V3H15M3 15V21H9M21 15V21H15",
    reset:"M4 9A8.5 8.5 0 1 1 4 16M4 3V9H10", play:"M6 4 20 12 6 20Z",
    pause:"M8 4V20M16 4V20", shield:"M12 2 21 6 19 15 12 22 5 15 3 6ZM12 2V22",
    sword:"M4 20 8 16M4 12 12 20M7 15 17 3 21 3 21 7 9 17Z",
    flask:"M8 2H16M10 2V9L3 20 5 22H19L21 20 14 9V2M7 14H17",
    heart:"M12 21 3 12Q-1 2 9 4L12 7 15 4Q25 2 21 12Z",
    stats:"M4 19V12H8V19ZM10 19V5H14V19ZM16 19V8H20V19Z",
    swap:"M3 7H21L17 3M21 17H3L7 21", book:"M2 5Q7 3 12 6 17 3 22 5V19Q17 17 12 20 7 17 2 19ZM12 6V20",
    pin:"M8 3H16L15 10 19 14H5L9 10ZM12 14V21",
    eye:"M2 12Q12 -2 22 12 12 26 2 12ZM15 12A3 3 0 1 1 9 12A3 3 0 1 1 15 12",
  };
  return `<svg class="symbol" viewBox="0 0 24 24" width="${size}" height="${size}" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[name]||paths.star}"/></svg>`;
}

// A small registration mark. Higher tiers keep a distinct shape without color.
const qualityMark = {
  common:"M3 6H9V8H3Z",
  uncommon:"M1 3 6 6 11 3V6L6 9 1 6Z",
  rare:"M6 0 12 6 6 12 0 6ZM6 3 3 6 6 9 9 6Z",
  epic:"M6 0 8 4 12 6 8 8 6 12 4 8 0 6 4 4Z",
  titan_set:"M0 2 4 5 6 0 8 5 12 2 10 10H2ZM2 11H10V12H2Z",
  mythic:"M0 2 6 4 12 2 8 7 9 11 6 9 3 11 4 7Z",
};
function quality(item) {
  return `<svg class="quality" role="img" aria-label="${pretty(item.rarity)}" viewBox="0 0 12 12" fill="currentColor" fill-rule="evenodd"><path d="${qualityMark[item.rarity]}"/></svg>`;
}
