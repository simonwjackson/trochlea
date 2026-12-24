// Turn the invented day in material/ into a folder that prepare.py and build.mjs read. node stand-in.mjs OUT [--words]
// --words uses the hard case: a picture whose own words stand near its edge.
import { copyFileSync, mkdirSync, readFileSync, readdirSync, writeFileSync } from 'node:fs'
const out = process.argv[2], from = new URL('../../../material/', import.meta.url), hard = process.argv.includes('--words'), day = JSON.parse(readFileSync(new URL('day.json', from)))
for (const f of ['stills', 'moments', 'frames']) mkdirSync(`${out}/${f}`, { recursive: true })
for (const v of day) copyFileSync(new URL(`stills/${v.id}${hard && v.id === 's07' ? '-words' : ''}.jpg`, from), `${out}/stills/${v.id}.jpg`)
for (const f of readdirSync(new URL('frames/', from))) copyFileSync(new URL(`frames/${f}`, from), `${out}/frames/${f}`)
const nine = readdirSync(new URL('moments/', from)).sort((a, b) => parseInt(a.split('-')[1]) - parseInt(b.split('-')[1])); nine.forEach((f, i) => copyFileSync(new URL(`moments/${f}`, from), `${out}/moments/${String(i).padStart(3, '0')}.jpg`))
writeFileSync(`${out}/days.json`, JSON.stringify([day], null, 1) + '\n')
const v = day[0], length = v.length.split(':').reduce((a, n) => a * 60 + +n, 0)
writeFileSync(`${out}/chosen.json`, JSON.stringify({ day: 0, first: { rest: { states: { 8: 'watched', 11: 'watched' } }, 'light-7': { states: { 8: 'watched', 11: 'watched' }, light: 7 } },
  watch: { title: v.title, channel: v.channel, length, clock: v.length, now: 930, nowText: '15:30', step: length / nine.length, offset: .5, skipped: [[760, 835]], frame: 'frames/s02.jpg', states: { video: {}, controls: {}, skipped: {} } } }, null, 1) + '\n')
