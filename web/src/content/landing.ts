// The words on the landing page. Every number comes from hero-data.json, which the engine makes.
export const hero = {
  title: ['Share the patterns.', 'Protect the people.'],
  lead: 'Turn a CSV into synthetic data, right in your browser.',
  start: 'Create synthetic CSV',
  sample: 'Try a sample',
  known: 'You know three things about Nadia',
  everyone: 'Every row in the file',
  // In the same order as `facts` in hero-data.json.
  facts: ['She lives in M4C', 'She was born in 1987', 'She’s a woman'],
  made: 'Nadia and her clinic are fictional.',
  switch: 'Which file to look in',
  real: { label: 'Real file', file: 'clinic_visits.csv', note: 'names removed' },
  synthetic: { label: 'Synthetic copy', file: 'clinic_visits-synthetic.csv', note: 'made by PengSynth' },
};

export const count = (n: number) => n.toLocaleString('en-US');

/** What the search says before every fact is ticked. */
export const part = (left: number, all: boolean) =>
  all
    ? { lead: 'Anyone could be Nadia.', then: 'Tick something you know about her.' }
    : { lead: left === 1 ? 'One row left.' : `${count(left)} rows left.`, then: 'Tick another fact to rule more people out.' };

const SMALL = ['No', 'One', 'Two', 'Three', 'Four', 'Five', 'Six', 'Seven', 'Eight', 'Nine', 'Ten'];
export const inWords = (n: number) => SMALL[n] ?? count(n);

export const cases = {
  title: 'Why removing names isn’t enough',
  lead: 'A few facts can identify someone. Each square represents one person in 100. Blue marks the difference between the two US estimates.',
  list: [
    {
      stat: '99 in 100',
      from: 'Eight film ratings',
      text: 'Netflix released ratings from 500,000 subscribers, without their names. Eight ratings and their rough dates were enough to single out 99% of the records.',
      sources: [{ label: 'Narayanan and Shmatikov, 2008', href: 'https://arxiv.org/abs/cs/0610105' }],
      sure: 99,
      likely: 0,
    },
    {
      stat: '63 to 87 in 100',
      from: 'ZIP code, date of birth and sex',
      text: 'Two studies estimated how many Americans had a unique combination of these facts. The first found 87%, the second 63%.',
      sources: [
        { label: 'Sweeney, 2000', href: 'https://dataprivacylab.org/projects/identifiability/paper1.pdf' },
        { label: 'Golle, 2006', href: 'https://crypto.stanford.edu/~pgolle/papers/census.pdf' },
      ],
      sure: 63,
      likely: 24,
    },
    {
      stat: '99.98 in 100',
      from: '15 basic facts',
      text: 'A statistical model estimated that 15 facts about someone would correctly pick out 99.98% of Americans, in any dataset that has them.',
      sources: [{ label: 'Rocher, Hendrickx and de Montjoye, 2019', href: 'https://www.nature.com/articles/s41467-019-10933-3' }],
      sure: 100,
      likely: 0,
    },
  ],
};

export const copying = {
  title: 'A copy can still expose a real row',
  lead: 'A generator can memorize a rare record and repeat it in the output. Look for the same highlighted visit in both files.',
  real: 'The real file',
  copy: 'Synthetic file without privacy controls',
  // An unusual person: very old, in a small area, with an uncommon diagnosis.
  row: ['M2H', '1933', 'F', 'Bipolar disorder'],
  made: 'An illustration. This person doesn’t exist.',
  check: 'Why a similarity check can leak data',
  checkText: 'In one study, attackers used similarity checks to recover 78 to 100% of the most unusual records.',
  source: { label: 'Ganev and De Cristofaro, 2023', href: 'https://arxiv.org/abs/2312.05114' },
  ours: 'How PengSynth protects each person',
  oursText: 'Differential privacy limits how much one person can change the result. You choose the strength of that limit.',
};

export const machine = {
  title: 'How PengSynth creates a new CSV',
  steps: [
    { name: 'Your file opens in this tab', text: 'In this example, each row represents one person. PengSynth sets aside names and IDs so it can generate replacements later.' },
    { name: 'It counts people', text: 'PengSynth counts visits by department. It also counts combinations of values, such as age and diagnosis.' },
    { name: 'It blurs every count', text: 'Adding a random change to each count makes it harder to tell whether one person was included.' },
    { name: 'It lets go of the rows', text: 'The generator now works only with the adjusted counts. It no longer needs the original rows.' },
    { name: 'It invents new people', text: 'PengSynth creates new rows from those counts and fills in fictional names and IDs.' },
  ],
  made: 'A small example with 24 made-up people.',
};

export const game = {
  title: 'Try to catch Nadia',
  lead: 'You know 30 people visited the clinic. A coin flip decides if Nadia also visited. Can you tell from the published count after PengSynth adds noise?',
  published: 'Published count',
  without: '30 without her',
  with: '31 with her',
  yes: 'She’s in',
  no: 'She’s not',
  again: 'Play again',
  level: 'Privacy level',
  many: 'Play 100 rounds for me',
  start: 'Is she in the file?',
  result: (right: boolean, wasIn: boolean) => `${right ? 'Right' : 'Wrong'}. She ${wasIn ? 'was' : 'wasn’t'} in.`,
  score: (right: number, of: number) => `You’ve been right ${right} time${right === 1 ? '' : 's'} in ${of}. A coin flip gets half.`,
  hundred: (right: number, limit: number) => `The best strategy was right ${right} times. At this level, no attack can average more than ${limit} in 100.`,
};

export const proof = {
  title: 'Your file stays in this tab',
  lead: 'The app runs locally. Your browser blocks outgoing connections, even to us. This landing page counts visits with Cloudflare Web Analytics. The app has no analytics.',
  send: 'Test the browser block',
  refused: 'Your browser refused.',
  notRefused: 'That went through, which should never happen here. Please don’t add a file, and tell us.',
  checks: [
    { name: 'Try it offline', text: 'Open the app, disconnect from the internet and generate a sample CSV.', link: { label: 'Open the tool', href: '/app' } },
    { name: 'Read the code', text: 'Explore the Rust engine and its privacy tests on GitHub.', link: { label: 'See it on GitHub', href: 'https://github.com/Pengopal/peng-synth' } },
  ],
};

export const limits = {
  title: 'Before you share',
  list: [
    { name: 'Small files', text: 'Under about 1,000 rows, the result is mostly noise. The tool warns you before you start.' },
    { name: 'Rare values', text: 'Small groups are folded into “Other”, and patterns that take three or more columns to see can fade.' },
    { name: 'Public information', text: 'Column names, types and decimal places aren’t protected. Nor is anything you mark as public.' },
    { name: 'Business totals', text: 'It protects people. A total, such as yearly sales, will still be about right.' },
    { name: 'Legal obligations', text: 'Synthetic data isn’t automatically outside privacy law. Ask someone who knows the rules where you are.' },
    { name: 'Browser extensions', text: 'Some extensions can read any page you open, and that includes this one.' },
  ],
};

export const end = { title: 'Create your synthetic CSV' };
