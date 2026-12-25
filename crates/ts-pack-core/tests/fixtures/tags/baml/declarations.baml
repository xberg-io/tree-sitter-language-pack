class Resume {
//    ^ definition.class
  function greet(self) -> string { self.name }
//         ^ definition.method
}
enum Color { RED }
//   ^ definition.class
interface Named { name string }
//        ^ definition.interface
type Id = string
//   ^ definition.type
client<llm> Brain { provider openai }
//          ^ definition.constant
generator Py { output_type python }
//        ^ definition.constant
retry_policy Twice { max_retries 2 }
//           ^ definition.constant
template_string Hi(name: string) #"Hello"#
//              ^ definition.function
function Extract(raw: string) -> Resume {
//       ^ definition.function
  let a = helper(raw)
//        ^ reference.call
  let b = Resume { name: raw.trim() }
//        ^ reference.class
  let c = raw.trim()
//            ^ reference.call
  let d = sql`select 1`
//        ^ reference.call
}
class Admin {
  implements Named {}
//           ^ reference.implementation
}
