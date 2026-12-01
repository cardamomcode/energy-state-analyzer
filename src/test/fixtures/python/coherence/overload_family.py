# Thirteen functions whose overloads name one case each; every implementation works on Shape.
from typing import overload


@overload
def open(shape: Circle) -> Circle: ...
def open(shape: Shape) -> Shape:
    return shape


@overload
def close(shape: Square) -> Square: ...
def close(shape: Shape) -> Shape:
    return shape


@overload
def audit(shape: Triangle) -> Triangle: ...
def audit(shape: Shape) -> Shape:
    return shape


@overload
def freeze(shape: Hexagon) -> Hexagon: ...
def freeze(shape: Shape) -> Shape:
    return shape


@overload
def merge(shape: Ellipse) -> Ellipse: ...
def merge(shape: Shape) -> Shape:
    return shape


@overload
def split(shape: Polygon) -> Polygon: ...
def split(shape: Shape) -> Shape:
    return shape


@overload
def rename(shape: Segment) -> Segment: ...
def rename(shape: Shape) -> Shape:
    return shape


@overload
def archive(shape: Sector) -> Sector: ...
def archive(shape: Shape) -> Shape:
    return shape


@overload
def restore(shape: Annulus) -> Annulus: ...
def restore(shape: Shape) -> Shape:
    return shape


@overload
def price(shape: Rhombus) -> Rhombus: ...
def price(shape: Shape) -> Shape:
    return shape


def label(count: int) -> int:
    return count


def weigh(count: int) -> int:
    return count


def route(count: int) -> int:
    return count
