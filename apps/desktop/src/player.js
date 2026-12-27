// The questions `media.rs` asks QuickTime Player about a document, for the system's JavaScript. Every event
// goes to the process by its number: one sent through an `Application` object opens the app again when the
// person quits it with the event under way. An event to a process that is gone fails, and opens nothing.
ObjC.import('AppKit');

const Descriptor = $.NSAppleEventDescriptor;

// An event waits for its answer, as the system's own scripts do, and may show nothing of the player's.
const WAIT = 0x03 | 0x10;
let waitSeconds = 60;

// The errors of an event whose process does not run, or ended before it answered.
const GONE = [-600, -609];

// The error of an event that got no answer in `waitSeconds`.
const LATE = -1712;

// The error of an event the person does not let this app send: the system asks once.
const REFUSED = -1743;

const failure = (said, number) =>
  Object.assign(new Error(`${said} (${number})`), { gone: GONE.includes(number), late: number === LATE, refused: number === REFUSED });

const code = (four) => [...four].reduce((n, c) => n * 256 + c.charCodeAt(0), 0);
const type = (four) => Descriptor.descriptorWithTypeCode(code(four));
const constant = (four) => Descriptor.descriptorWithEnumCode(code(four));

const record = (kind, parts) => {
  const all = Descriptor.recordDescriptor;
  for (const [key, value] of Object.entries(parts)) all.setDescriptorForKeyword(value, code(key));
  return all.coerceToDescriptorType(code(kind));
};
const object = (want, form, seld, from) => record('obj ', { want: type(want), form: constant(form), seld, from });
const property = (of, name) => object('prop', 'prop', type(name), of);

// Sends the event `name`, its class and its own code, to the process `pid`; the answer's value.
const send = (pid, name, direct, parameters = {}) => {
  const event = Descriptor.appleEventWithEventClassEventIDTargetDescriptorReturnIDTransactionID(
    code(name.slice(0, 4)), code(name.slice(4)), Descriptor.descriptorWithProcessIdentifier(pid), -1, 0);
  event.setParamDescriptorForKeyword(direct, code('----'));
  for (const [key, value] of Object.entries(parameters)) event.setParamDescriptorForKeyword(value, code(key));
  const why = $();
  const answer = event.sendEventWithOptionsTimeoutError(WAIT, waitSeconds, why);
  if (answer.isNil()) throw failure(why.localizedDescription.js, Number(why.code));
  const failed = answer.paramDescriptorForKeyword(code('errn'));
  if (!failed.isNil() && Number(failed.int32Value) !== 0) {
    const said = answer.paramDescriptorForKeyword(code('errs'));
    throw failure(said.isNil() ? name : said.stringValue.js, Number(failed.int32Value));
  }
  return answer.paramDescriptorForKeyword(code('----'));
};

// The player that runs as `pid`, as `p`, and its first document and window of the name `name`, as `d` and `w`.
const playerOf = (pid, name) => {
  const app = Descriptor.nullDescriptor;
  const each = Descriptor.descriptorWithDescriptorTypeData(code('exmn'), $.NSData.data);
  const named = record('cmpd', { obj1: property(each, 'pnam'), relo: constant('=   '), obj2: Descriptor.descriptorWithString(name) });
  const first = (kind) => object(kind, 'indx', Descriptor.descriptorWithInt32(1), object(kind, 'test', named, app));
  const document = first('docu');
  const exists = (of) => Boolean(send(pid, 'coredoex', of).booleanValue);
  const yes = (of, which) => Boolean(send(pid, 'coregetd', property(of, which)).booleanValue);
  const real = (of, which) => Number(send(pid, 'coregetd', property(of, which)).doubleValue);
  return {
    p: { frontmost: () => yes(app, 'pisf') },
    w: { exists: () => exists(first('cwin')) },
    d: {
      exists: () => exists(document),
      playing: () => yes(document, 'play'),
      presenting: () => yes(document, 'pres'),
      currentTime: () => real(document, 'time'),
      duration: () => real(document, 'durn'),
      // Closed without a question about saving.
      close: () => send(pid, 'coreclos', document, { savo: constant('no  ') }),
    },
  };
};
