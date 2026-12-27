turf
	density = 1

obj
	item
		name = "sword"

mob
	var/obj/item/held = null

	proc
		attack()
			heal(1)
			src.update(/obj/item)

	Login()
		heal(2)
