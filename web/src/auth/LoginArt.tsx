import { memo } from "react";
import { LP } from "./logoPath";

// Port of the approved demo's artSvg(): shield, quill and key, laurel, stars, R logo, ribbon.
const f = (n: number) => (+n).toFixed(1);
const D = Math.PI / 180;

const fan = (x: number, y: number, sx: number, sy: number) => {
  let d = "";
  for (const r of [22, 30, 38]) d += `M${x + sx * r} ${y}A${r} ${r} 0 0 ${sx * sy > 0 ? 1 : 0} ${x} ${y + sy * r}`;
  for (let a = 0; a <= 90; a += 15) {
    const t = a * D;
    d += `M${f(x + sx * 12 * Math.cos(t))} ${f(y + sy * 12 * Math.sin(t))}L${f(x + sx * 38 * Math.cos(t))} ${f(y + sy * 38 * Math.sin(t))}`;
  }
  return d;
};

const SH = "M180 214H420V398C420 478 362 530 300 562C238 530 180 478 180 398Z";
const SH2 = "M192 226H408V396C408 470 354 518 300 548C246 518 192 470 192 396Z";

const u = (x: number) => Math.min(1, Math.max(0, (40 - x) / 135));
const yu = (x: number) => -21 * Math.sin(Math.PI * Math.pow(u(x), 0.7));
const yl = (x: number) => 13 * Math.sin(Math.PI * Math.pow(u(x), 0.7));

function quill() {
  let eu = "";
  let el = "";
  for (let x = 40; x >= -95; x -= 3) {
    eu += (eu ? "L" : "M") + f(x) + " " + f(yu(x));
    el += (el ? "L" : "M") + f(x) + " " + f(yl(x));
  }
  let barbs = "";
  for (let x = 36; x >= -86; x -= 3.2) {
    if (Math.abs(x + 30) < 2 || Math.abs(x - 6) < 2) continue;
    barbs += `M${f(x)} -.6L${f(x - 8)} ${f(yu(x - 8) * 0.97)}M${f(x)} .6L${f(x - 7)} ${f(yl(x - 7) * 0.95)}`;
  }
  let fill = "M40 0";
  for (let x = 40; x >= -95; x -= 3) fill += `L${f(x)} ${f(yu(x))}`;
  for (let x = -95; x <= 40; x += 3) fill += `L${f(x)} ${f(yl(x))}`;
  fill += "Z";
  return { fill, barbs, edge: `${eu}M40 0${el.slice(el.indexOf("L"))}` };
}

type Leaf = { x: number; y: number; deg: number; L: number; delay: string };
type Berry = { x: number; y: number };

function wreath() {
  const stems: string[] = [];
  const leaves: Leaf[] = [];
  const berries: Berry[] = [];
  let li = 0;
  const leaf = (x: number, y: number, deg: number, L: number) =>
    leaves.push({ x, y, deg, L, delay: `${(1 + li++ * 0.03).toFixed(2)}s` });
  for (const s of [1, -1]) {
    const P0 = [300 + s * 18, 580];
    const P1 = [300 + s * 150, 566];
    const P2 = [300 + s * 168, 420];
    const P3 = [300 + s * 130, 262];
    const B = (t: number) => {
      const v = 1 - t;
      return [0, 1].map((i) => v * v * v * P0[i] + 3 * v * v * t * P1[i] + 3 * v * t * t * P2[i] + t * t * t * P3[i]);
    };
    stems.push(`M${P0}C${P1} ${P2} ${P3}`);
    for (let i = 1; i <= 14; i++) {
      const t = i / 15;
      const [x, y] = B(t);
      const [x2, y2] = B(t + 0.01);
      const tang = Math.atan2(y2 - y, x2 - x) / D;
      const L = 20 - t * 8;
      for (const side of [-1, 1]) leaf(x, y, tang + side * 40, L);
      if (i % 4 === 2) berries.push({ x: x - s * 7, y: y + 3 });
    }
    const [x, y] = B(1);
    const [x0, y0] = B(0.99);
    leaf(x, y, Math.atan2(y - y0, x - x0) / D, 14);
  }
  return { stems, leaves, berries };
}

const star = (x: number, y: number, R: number) => {
  let d = "";
  for (let i = 0; i < 10; i++) {
    const t = (i / 10) * Math.PI * 2 - Math.PI / 2;
    const q = i % 2 ? R * 0.42 : R;
    d += (i ? "L" : "M") + f(x + q * Math.cos(t)) + " " + f(y + q * Math.sin(t));
  }
  return d + "Z";
};

const Q = quill();
const W = wreath();
const corners: [number, number][] = [
  [36, 36],
  [564, 36],
  [36, 764],
  [564, 764],
];

export const LoginArt = memo(function LoginArt() {
  return (
    <svg className="art" viewBox="0 0 600 800" preserveAspectRatio="xMidYMid meet" aria-hidden="true">
      <defs>
        <pattern id="hx" width="5" height="5" patternUnits="userSpaceOnUse" patternTransform="rotate(45)">
          <line x1="0" y1="0" x2="0" y2="5" stroke="#cdac6c" strokeWidth=".5" />
        </pattern>
        <clipPath id="shc">
          <path d={SH2} />
        </clipPath>
        <path id="rp" d="M196 606.7Q300 628.7 404 606.7" />
      </defs>
      <g className="frm">
        <rect className="fr" x="26" y="26" width="548" height="748" />
        <rect className="dent" x="36" y="36" width="528" height="728" />
        <rect className="fr2" x="46" y="46" width="508" height="708" />
        <rect className="fr" x="52" y="52" width="496" height="696" />
        <path className="fan" d={fan(52, 52, 1, 1) + fan(548, 52, -1, 1) + fan(52, 748, 1, -1) + fan(548, 748, -1, -1)} />
        {corners.map(([x, y]) => (
          <rect key={`${x}-${y}`} className="cdm" x={x - 5} y={y - 5} width="10" height="10" transform={`rotate(45 ${x} ${y})`} />
        ))}
      </g>
      <g className="wr">
        {W.stems.map((d) => (
          <path key={d} className="st" d={d} />
        ))}
        {W.leaves.map((l, i) => (
          <g key={i} transform={`translate(${f(l.x)} ${f(l.y)}) rotate(${f(l.deg)})`}>
            <g className="lf" style={{ animationDelay: l.delay }}>
              <path
                className="lv"
                d={`M0 0C${f(l.L * 0.3)} ${f(-l.L * 0.3)} ${f(l.L * 0.7)} ${f(-l.L * 0.27)} ${f(l.L)} 0C${f(l.L * 0.7)} ${f(l.L * 0.25)} ${f(l.L * 0.3)} ${f(l.L * 0.28)} 0 0Z`}
              />
              <path className="lr" d={`M${f(l.L * 0.1)} 0L${f(l.L * 0.85)} 0`} />
            </g>
          </g>
        ))}
        {W.berries.map((b, i) => (
          <circle key={i} className="by" cx={f(b.x)} cy={f(b.y)} r="2.3" />
        ))}
      </g>
      <g className="shd">
        <path className="sh" d={SH} />
        <rect className="hx" x="180" y="214" width="240" height="350" fill="url(#hx)" clipPath="url(#shc)" />
        <path className="sh2" d={SH2} />
        <path className="sh3" d="M204 238H396" />
      </g>
      <g className="emb">
        <g transform="translate(300 368) rotate(128) scale(1.4)">
          <path className="qf" d={Q.fill} />
          <path className="qb" d={Q.barbs} />
          <path className="qe" d={Q.edge} />
          <path className="qr" d="M-95 0Q-20 -1.5 80 0" />
          <path className="qn" d="M78 -2.6L98 0L78 2.6ZM84 0H95" />
          <path className="qr" d="M44 -2.2H78M44 2.2H78" />
        </g>
        <g transform="translate(300 368) rotate(52) scale(1.4)">
          <circle className="kf" cx="-78" cy="0" r="21" />
          <circle className="kl" cx="-78" cy="0" r="14" />
          {[0, 90, 180, 270].map((a) => (
            <circle key={a} className="kl" cx={f(-78 + 6.5 * Math.cos(a * D))} cy={f(6.5 * Math.sin(a * D))} r="4.6" />
          ))}
          <path className="kf" d="M-57 -3.6H80V3.6H-57Z" />
          <rect className="kf" x="-55" y="-7.5" width="7" height="15" />
          <rect className="kf" x="-45" y="-6" width="3.5" height="12" />
          <path className="kf" d="M52 3.6V25H59V17H65V25H72V13H80V3.6Z" />
          <path className="kl" d="M-40 0H76" />
        </g>
      </g>
      <path className="rl" transform="translate(286.3 106) scale(.6)" d={LP} />
      <g className="stars">
        <path className="sr" d={star(300, 172, 11)} />
        <path className="sr" d={star(262, 182, 6)} />
        <path className="sr" d={star(338, 182, 6)} />
      </g>
      <g className="rib">
        <path className="rbk" d="M200 600L150 600L168 614L150 628L204 628Z" />
        <path className="rbk" d="M400 600L450 600L432 614L450 628L396 628Z" />
        <path className="rbf" d="M194 620L204 628L204 616Z" />
        <path className="rbf" d="M406 620L396 628L396 616Z" />
        <path className="rbm" d="M194 590Q300 612 406 590L406 616Q300 638 194 616Z" />
        <text className="rbt" textAnchor="middle">
          <textPath href="#rp" startOffset="50%">
            ROISEY
          </textPath>
        </text>
      </g>
      <g className="lk">
        <path className="fl" d="M236 682C214 682 206 674 186 676C170 678 160 688 146 682C138 678 140 669 148 670C154 671 154 678 149 678" />
        <path className="fl" d="M364 682C386 682 394 674 414 676C430 678 440 688 454 682C462 678 460 669 452 670C446 671 446 678 451 678" />
        <rect className="cdm" x="238" y="678" width="8" height="8" transform="rotate(45 242 682)" />
        <rect className="cdm" x="354" y="678" width="8" height="8" transform="rotate(45 358 682)" />
        <text className="ew" x="305" y="690" textAnchor="middle">
          ELSE
        </text>
      </g>
    </svg>
  );
});
