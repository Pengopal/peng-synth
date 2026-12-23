// The words on the landing page. Every number comes from hero-data.json, which the engine makes.
export const hero = {
  title: ['Share the data.', 'Not the people in it.'],
  lead: 'Turn a CSV of real people into invented ones, in your browser. Nothing is uploaded.',
  start: 'Try it with your CSV',
  sample: 'or use sample data',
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
  title: 'Taking the names out has never been enough',
  lead: 'It has gone wrong for years. Each line below is one person in 100. The solid ones could be singled out.',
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
      text: 'That’s how many people in the US are likely the only one with their combination. The first study said 87%. A later one, on newer census data, said 63%.',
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
  title: '“Synthetic” doesn’t mean private',
  lead: 'Many generators learn straight from the real rows. When someone is unusual, the generator can repeat them word for word.',
  real: 'The real file',
  copy: 'A copy from an ordinary generator',
  // An unusual person: very old, in a small area, with an uncommon diagnosis.
  row: ['M2H', '1933', 'F', 'Bipolar disorder'],
  made: 'An illustration. This person doesn’t exist.',
  check: 'Can’t you check that the copy isn’t too similar?',
  checkText: 'That check looks at the real rows, so it leaks too. In one study, attackers used those very checks to recover 78 to 100% of the most unusual records.',
  source: { label: 'Ganev and De Cristofaro, 2023', href: 'https://arxiv.org/abs/2312.05114' },
  ours: 'So we never compare',
  oursText: 'PengSynth doesn’t look at the copy and hope. It limits, with maths, how much any one person can change the result.',
};

export const machine = {
  title: 'Keep the patterns. Let go of the people.',
  steps: [
    { name: 'Your file opens in this tab', text: 'Every line here is one person. Names and IDs are set aside straight away and never copied. New ones get made up at the end.' },
    { name: 'It counts people', text: 'Rows become counts: how many people each department saw, for example. It counts every column, and pairs of columns that go together, such as age and diagnosis.' },
    { name: 'It blurs every count', text: 'Random noise goes on each count. Some go up, some go down. That way nobody can be sure whether any one person was there at all.' },
    { name: 'It lets go of the rows', text: 'From here on, the engine uses only the blurred counts. Nothing after this point looks at a real person.' },
    { name: 'It invents new people', text: 'New rows are filled in until their counts match the blurred ones. The patterns carry over. The people don’t.' },
  ],
  made: 'A small example with 24 made-up people.',
};

export const game = {
  title: 'Try to catch Nadia',
  lead: 'You’re the attacker, and you know almost everything. Thirty people had a mental health visit, and you know them all. We flip a coin to decide whether Nadia is the 31st, then publish the count with our real noise on it.',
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
  title: 'Don’t take our word for it',
  lead: 'Your file stays in this tab, and your browser enforces it. This rule comes with the tool, and blocks the connections a page uses to send data. Even to us. This page has one exception: it counts visits with Cloudflare Web Analytics, without cookies. The tool doesn’t.',
  code: 'connect-src \'none\'',
  page: 'This page',
  internet: 'The internet',
  send: 'Try to send something',
  refused: 'Your browser refused.',
  notRefused: 'That went through, which should never happen here. Please don’t add a file, and tell us.',
  checks: [
    { name: 'Pull the plug', text: 'Open the tool, turn off your Wi-Fi, then make your file. It works just the same.', link: { label: 'Open the tool', href: '/app' } },
    { name: 'Read the code', text: 'The engine is written in Rust and anyone can read it, including the tests that try to break its privacy.', link: { label: 'See it on GitHub', href: 'https://github.com/Pengopal/peng-synth' } },
  ],
};

export const limits = {
  title: 'What it can’t do',
  list: [
    { name: 'Tiny files', text: 'Under about 1,000 rows, the result is mostly noise. The tool warns you before you start.' },
    { name: 'Rare people and fine detail', text: 'Small groups are folded into “Other”, and patterns that take three or more columns to see can fade. That’s the price of privacy.' },
    { name: 'Hide your column names', text: 'Column names, types and decimal places aren’t protected. Nor is anything you mark as public.' },
    { name: 'Guard company secrets', text: 'It protects people. A total, such as yearly sales, will still be about right.' },
    { name: 'Settle the law', text: 'Synthetic data isn’t automatically outside privacy law. Ask someone who knows the rules where you are.' },
    { name: 'Stop a bad browser extension', text: 'Some extensions can read any page you open, and that includes this one.' },
  ],
};

export const end = { title: 'Make a copy with nobody in it' };
