import { Desk } from './Desk.tsx';
import styles from './Site.module.css';

const CODE = 'https://github.com/zohad1/file-memory';
const PROGRAM = `${CODE}/releases/latest/download/file-memory.exe`;

const WHAT_IF = [
  [
    'The power goes off while it saves?',
    'Each round of copies is one new file. It gets its name only after the drive says that it is written, and it is never changed after that. So a round is there completely, or not at all.',
  ],
  [
    'Ransomware locks all my files?',
    'It cannot tell what is ransomware, but it sees many files change at once, warns you, and keeps every file as it was before. One click brings all files back as they were a moment before. A second place on a USB stick that is not plugged in is out of reach for any program.',
  ],
  [
    'The drive goes bad?',
    'It reads its own copies again, bit by bit, and compares them with their fingerprints. What is damaged comes back from the second place.',
  ],
  [
    'This program is gone one day?',
    'The copies are in simple files. A short Python script, which needs nothing else, takes everything out. It is next to the program on GitHub.',
  ],
  [
    'I need the room?',
    'Files are cut into pieces, and a piece that is there already is not saved again. After a week, copies become fewer: one for each hour, and after two months one for each day.',
  ],
] as const;

const CANNOT = [
  'A program that wants to destroy the memory itself, and runs as you, can delete it. That is what the second place is for.',
  'It keeps files, not programs or Windows. It is no picture of your whole computer.',
  'Files that a program holds closed all the time, such as the mail file of Outlook, cannot be read while that program runs.',
  'Files that OneDrive keeps only in the cloud are left out, because reading them would load them all.',
];

export function Site() {
  return (
    <>
      <header className={styles.hero}>
        <p className={styles.name}>
          <img src="/icon.svg" alt="" width="32" height="32" />
          File Memory
        </p>
        <h1>
          Saved over it?
          <span>The old one is still there.</span>
        </h1>
        <p className={styles.lead}>
          A small free program for Windows. Each time a file changes it keeps a copy, and it tells
          you in words what changed. Any copy comes back with one click.
        </p>
        <p className={styles.get}>
          <a className={styles.download} href={PROGRAM}>
            Download for Windows
          </a>
          <span>One file of 3 MB. No account, no internet, nothing to install.</span>
        </p>
      </header>
      <main>
        <section className={styles.demo} aria-labelledby="try">
          <h2 id="try">Try it here first</h2>
          <Desk />
        </section>

        <section className={styles.questions} aria-labelledby="what-if">
          <h2 id="what-if">What if…</h2>
          <dl>
            {WHAT_IF.map(([question, answer]) => (
              <div key={question}>
                <dt>{question}</dt>
                <dd>{answer}</dd>
              </div>
            ))}
          </dl>
        </section>

        <section className={styles.proof} aria-labelledby="proof">
          <div>
            <h2 id="proof">Tested by breaking it</h2>
            <p>
              A test pulls the plug at a random step, on a pretended drive that loses, cuts or mixes
              up everything that it was not yet asked to keep. After each cut, all copies are read
              again. Then the real program is killed while it works, half of the times in the middle
              of writing a file.
            </p>
          </div>
          <table>
            <thead>
              <tr>
                <th scope="col">Test</th>
                <th scope="col">Times</th>
                <th scope="col">Copies lost</th>
              </tr>
            </thead>
            <tbody>
              <tr>
                <th scope="row">Power cut on a pretended drive</th>
                <td>12,000</td>
                <td>0</td>
              </tr>
              <tr>
                <th scope="row">Real program killed on Windows</th>
                <td>60</td>
                <td>0</td>
              </tr>
            </tbody>
          </table>
        </section>

        <section className={styles.limits} aria-labelledby="cannot">
          <h2 id="cannot">What it cannot do</h2>
          <ul>
            {CANNOT.map((one) => (
              <li key={one}>{one}</li>
            ))}
          </ul>
        </section>

        <section className={styles.start} aria-labelledby="start">
          <h2 id="start">Start before you need it</h2>
          <p>
            It can only remember what changes from now on. Windows will warn you the first time,
            because this program has no paid signature: choose “More info” and “Run anyway”, or read
            the code and build it yourself.
          </p>
          <p>
            <a className={styles.download} href={PROGRAM}>
              Download for Windows
            </a>
            <a href={CODE}>Read the code</a>
          </p>
        </section>
      </main>
    </>
  );
}
