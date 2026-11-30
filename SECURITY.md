# Security policy

## Reporting a vulnerability

Please report vulnerabilities **privately**, through GitHub's private
vulnerability reporting:
<https://github.com/Aravindargutus/monarch/security/advisories/new>.

Do not open a public issue for a vulnerability.

Please include:

- what is affected (crate, version or commit);
- how to reproduce it;
- what you think the impact is.

You will get an acknowledgement within 7 days. We will keep you informed while
we work on a fix, and credit you in the advisory unless you ask us not to.

## What is in scope

Monarch produces evidence that safety-critical software was tested against its
requirements (DO-178C). Besides the usual issues, such as memory safety or
code execution from crafted input, we treat these as vulnerabilities:

- a failing, crashed, timed-out or skipped test reported as passed;
- a result attributed to the wrong test case or requirement;
- a results record, JUnit report or coverage attribution that can be altered
  or forged without the change being detected where Monarch claims it would be
  detected;
- a test escaping the isolation Monarch documents (child process, timeout).

## Supported versions

| Version | Supported |
|---|---|
| 0.1.x | yes |

## Not in scope

- vulnerabilities in the code under test;
- issues that need an attacker who can already modify your build or your
  repository.
