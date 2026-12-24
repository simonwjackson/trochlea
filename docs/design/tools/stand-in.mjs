// Turn the invented day in material/ into a folder that prepare.py and build.mjs read. node stand-in.mjs OUT [--words]
// --words uses the hard case: a picture whose own words stand near its edge.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
const out = process.argv[2], from = new URL('../../../material/', import.meta.url), hard = process.argv.includes('--words'), day = JSON.parse(readFileSync(new URL('day.json', from)))
for (const f of ['stills', 'moments', 'frames']) mkdirSync(`${out}/${f}`, { recursive: true })
for (const v of day) copyFileSync(new URL(`stills/${v.id}${hard && v.id === 's07' ? '-words' : ''}.jpg`, from), `${out}/stills/${v.id}.jpg`)
for (const f of readdirSync(new URL('frames/', from))) copyFileSync(new URL(`frames/${f}`, from), `${out}/frames/${f}`)
const nine = readdirSync(new URL('moments/', from)).sort((a, b) => parseInt(a.split('-')[1]) - parseInt(b.split('-')[1])); nine.forEach((f, i) => copyFileSync(new URL(`moments/${f}`, from), `${out}/moments/${String(i).padStart(3, '0')}.jpg`))
// The words of the reasons are the guide's: always "Because you follow", with the name, or "it" for the channel itself
const said = v => { const [, kind, who] = v.why.match(/^(New from|Like) (.*)$/) ?? []; return { ...v, fresh: kind === 'New from', why: kind === 'Like' ? `Because you follow ${who}` : '' } }
writeFileSync(`${out}/days.json`, JSON.stringify([day.map(said)], null, 1) + '\n')
const v = day[0], length = v.length.split(':').reduce((a, n) => a * 60 + +n, 0), clock = s => `${Math.floor(s / 60)}:${String(Math.round(s) % 60).padStart(2, '0')}`, step = length / nine.length, now = Math.round(7.5 * step) // the frame belongs to the eighth moment
const watched = { 8: 'watched', 11: 'watched' }, light = (n, side) => ({ states: watched, light: n, side }), late = [[now - 44, now - 4, 'Sponsor']]
writeFileSync(`${out}/chosen.json`, JSON.stringify({ day: 0, first: { rest: { states: watched }, 'light-4': light(4, 'above'), 'light-7': light(7, 'above'), 'light-12': light(12, 'above') },
  watch: { title: v.title, channel: v.channel, length, clock: v.length, now, nowText: clock(now), nowMoment: 7, step, offset: .5, skipped: [[Math.round(4.2 * step), Math.round(4.2 * step) + 40, 'Sponsor']], frame: 'frames/s02.jpg',
    states: { video: {}, controls: {}, noted: { as: 'controls', noted: true, skipped: late }, skipped: { skipped: late }, end: {} } } }, null, 1) + '\n')
