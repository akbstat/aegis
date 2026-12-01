# A credential covers exactly one model

The application stores an LLM credential as one indivisible thing: a name, a
base URL, an API key and a model id. The reference design this crate was built
from separated the *endpoint* (base URL + API key, one per API root, serving
many models) from the *model* (a catalogue row carrying an id and a context
window), so one provider serving three models meant one endpoint and three
models.

We collapsed them. A provider that serves three models is three credentials,
each with its own copy of the same base URL and API key. The duplication is
deliberate: it makes "the model in use" a single value rather than a join
across two tables, and it lets a credential be activated, edited and deleted as
one unit.

The context window moved with the model, onto the credential, as a nullable
column — a model added later has no measured window until one is recorded, and
the application then assumes a conservative one rather than none.

A consequence worth remembering: a conversation does **not** name a
credential. The credentials are global to the application and at most one is
active, so the model in use is a property of the application, not of a
conversation. Changing the model means activating a different credential.
