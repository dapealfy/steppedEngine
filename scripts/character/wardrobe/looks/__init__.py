"""What each chain sells. Every garment is a few lines that say how it is painted."""

SOLD = []


def shop(name):
    """`sold = shop("...")`, and then `@sold(id, name, cut, price)` before a function that paints a cloth.Cloth."""

    def sold(id, shown, cut, price):
        def keep(paint):
            SOLD.append(dict(id=id, shown=shown, cut=cut, price=price, shop=name, paint=paint))
            return paint

        return keep

    return sold
